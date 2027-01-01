//! What a model may do in ClipX. The tools go through the same contracts as the local API,
//! so URLs, files and options are validated by the services themselves; here the shape of
//! every argument is checked first. There is no tool that runs a command, touches the
//! file system directly or reads settings or credentials.

use crate::{
    chat::{Target, ToolCall, ToolSpec},
    history::CardState,
    plan::PLAN,
};
use clipx_core::{
    DownloadPriority, MediaKind, State,
    downloads::{Download, DownloadError, Downloads, NewDownload, Profiles},
    library::{Collection, FilterState},
    media_ops::{
        MediaError, MediaOperations, MediaRequest, NewCompression, NewConversion, NewTrim,
        Operation, OperationState,
    },
    profiles::{
        AUDIO_BITRATE_OPTIONS, AUDIO_CODEC_OPTIONS, AUDIO_FORMAT_OPTIONS, DownloadProfile,
        DuplicateBehavior, FPS_OPTIONS, PlaylistBehavior, ProfileChange, ProfileEditor,
        ProfileFields, ProfileMediaType, QualityFallback, RESOLUTION_OPTIONS, VIDEO_CODEC_OPTIONS,
        VIDEO_FORMAT_OPTIONS,
    },
    redact_sensitive,
    removal::{MAX_ITEMS, PlannedItem, Removal, RemovalError},
};
use futures_lite::future::block_on;
use serde_json::{Map, Value, json};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

const LIST_DEFAULT: u64 = 20;
const LIST_MAX: u64 = 50;
/// How long one wait lasts before reporting the work as unfinished.
const WAIT_LIMIT: Duration = Duration::from_secs(30 * 60);
const WAIT_POLL: Duration = Duration::from_millis(500);
/// Formats the download engine writes by itself; the others go through the converter.
const DOWNLOAD_FORMATS: [&str; 8] = ["mp4", "mkv", "mp3", "m4a", "opus", "ogg", "flac", "wav"];
/// Files of a playlist listed to the model.
const PLAYLIST_FILES: usize = 20;
/// How long the download engine is given to learn of a changed profile.
const PROFILE_WAIT: Duration = Duration::from_secs(3);
/// The longest answer given back to the model.
const RESULT_LIMIT: usize = 24_000;

fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

/// Tools that only talk with the person; they stay when the others are turned off.
pub fn converses(tool: &str) -> bool {
    matches!(tool, ASK | SUGGEST | PLAN)
}

pub const ASK: &str = "ask_user";
pub const SUGGEST: &str = "suggest_actions";
const OPTIONS_MAX: usize = 8;
const SUGGESTIONS_MAX: usize = 3;

/// What a call that changes something acts on; `None` for one that only reads or talks.
pub fn subject(tool: &str, arguments: &Value) -> Option<String> {
    let field = match tool {
        "start_download" => "url",
        "convert_media" | "compress_media" | "trim_media" => "input",
        "set_favorite" | "cancel_download" | "retry_download" | "cancel_operation" => "id",
        "create_profile" => "name",
        "remove_from_library" | "delete_media_files" => "ids",
        "update_profile" | "select_profile" | "delete_profile" => "profile",
        _ => return None,
    };
    match &arguments[field] {
        Value::String(text) => Some(text.clone()),
        Value::Number(id) => Some(id.to_string()),
        ids @ Value::Array(_) => Some(ids.to_string()),
        _ => None,
    }
}

/// Where watched work stands.
pub(crate) enum Status {
    Busy,
    /// Removed, or from an earlier run of the application.
    Gone,
    Ended {
        title: String,
        state: CardState,
        details: Value,
    },
}

/// A question put to the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub question: String,
    pub options: Vec<String>,
    /// Several options may be picked.
    pub multiple: bool,
    /// An answer in the person's own words is accepted.
    pub custom: bool,
}

/// What the person answered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub selected: Vec<String>,
    pub custom: Option<String>,
}

/// The tools, in an order that never changes within a conversation.
pub fn specs() -> Vec<ToolSpec> {
    let text = |description: &str| json!({"type": "string", "description": description});
    let number = |description: &str| json!({"type": "number", "description": description});
    let integer = |description: &str| json!({"type": "integer", "description": description});
    let flag = |description: &str| json!({"type": "boolean", "description": description});
    let choice = |options: &[&str]| json!({"type": "string", "enum": options});
    let texts = |description: &str| json!({"type": "array", "items": {"type": "string"}, "description": description});
    let download_id = || object(json!({"id": integer("Download id")}), &["id"]);
    let operation_id = || {
        object(
            json!({"id": text("Operation id, such as convert-1")}),
            &["id"],
        )
    };
    let input = || text("Absolute path of the media file");
    let then = || {
        text(
            "The user's remaining steps once this finishes; ClipX then writes to you so \
             you can carry them out. Leave out when nothing follows.",
        )
    };
    let spec = |name, description, parameters| ToolSpec {
        name,
        description,
        parameters,
    };
    vec![
        spec(
            "list_downloads",
            "Lists the library: every download, the favorites or the history, newest first.",
            object(
                json!({
                    "collection": choice(&["all", "favorites", "history"]),
                    "query": text("Part of the name"),
                    "limit": integer("1 to 50, default 20"),
                }),
                &[],
            ),
        ),
        spec(
            "get_download",
            "Shows one download and its progress.",
            download_id(),
        ),
        spec(
            "start_download",
            "Adds a public web address to the download queue. Anything left out follows the \
             user's profile. Returns at once, before the file exists.",
            object(
                json!({
                    "url": text("http or https address"),
                    "kind": choice(&["video", "audio"]),
                    "max_height": integer("Highest video height, 144 to 4320"),
                    "format": choice(&DOWNLOAD_FORMATS),
                    "video_codec": choice(&["h264", "hevc", "vp9", "av1"]),
                    "audio_codec": choice(&["aac", "opus", "mp3", "flac"]),
                    "audio_bitrate": integer("kbit/s for lossy audio: 96, 128, 192, 256 or 320"),
                    "fps_limit": integer("24, 30 or 60"),
                    "playlist": flag("True to download a whole playlist"),
                    "profile": text("Name or id of a download profile; the active one if left out"),
                    "then": then(),
                }),
                &["url"],
            ),
        ),
        spec(
            "wait_for_download",
            "Waits until a download finishes and returns its real result. Use it before \
             converting the file or saying it is done.",
            download_id(),
        ),
        spec(
            "cancel_download",
            "Cancels a queued or running download.",
            download_id(),
        ),
        spec(
            "retry_download",
            "Queues a failed, cancelled, paused or interrupted download again.",
            object(
                json!({"id": integer("Download id"), "then": then()}),
                &["id"],
            ),
        ),
        spec(
            "list_operations",
            "Lists conversions, compressions and trims since ClipX started.",
            object(json!({}), &[]),
        ),
        spec(
            "get_operation",
            "Shows one operation and its progress.",
            operation_id(),
        ),
        spec(
            "wait_for_operation",
            "Waits until a conversion, compression or trim finishes and returns its real result.",
            operation_id(),
        ),
        spec(
            "convert_media",
            "Converts a media file to another format. The original is kept.",
            object(
                json!({
                    "input": input(),
                    "format": text("Target extension, such as mp4, mkv, mp3, wav or gif"),
                    "resolution": text("Leave out to keep the default"),
                    "fps": text("Leave out to keep the default"),
                    "video_codec": text("Leave out to keep the default"),
                    "audio_codec": text("Leave out to keep the default"),
                    "video_bitrate": text("Leave out to keep the default"),
                    "audio_bitrate": text("Leave out to keep the default"),
                    "quality": integer("CRF 0-51 for video, 1-100 for webp"),
                    "remux_only": flag("Change the container without re-encoding"),
                    "then": then(),
                }),
                &["input", "format"],
            ),
        ),
        spec(
            "compress_media",
            "Writes a smaller copy of a video or audio file. The original is kept.",
            object(
                json!({
                    "input": input(),
                    "mode": choice(&["quality", "balanced", "max_compression"]),
                    "target_size_mb": number("Approximate size wanted, video only"),
                    "resolution": text("Leave out to keep the default"),
                    "fps": text("Leave out to keep the default"),
                    "then": then(),
                }),
                &["input"],
            ),
        ),
        spec(
            "trim_media",
            "Saves a part of a media file as a new file. The original is kept.",
            object(
                json!({
                    "input": input(),
                    "start_secs": number("Start in seconds"),
                    "end_secs": number("End in seconds"),
                    "lossless": flag("Copy without re-encoding"),
                    "name": text("File name without folder or extension"),
                    "then": then(),
                }),
                &["input", "start_secs", "end_secs"],
            ),
        ),
        spec(
            "cancel_operation",
            "Cancels an unfinished conversion, compression or trim.",
            operation_id(),
        ),
        spec(
            "list_profiles",
            "Lists the user's download profiles and which one is active.",
            object(json!({}), &[]),
        ),
        spec(
            "get_profile",
            "Shows the preferences of one download profile.",
            object(json!({"profile": text("Name or id")}), &["profile"]),
        ),
        spec(
            "create_profile",
            "Creates a download profile. It can be used by start_download right away.",
            object(profile_properties(), &["name"]),
        ),
        spec(
            "update_profile",
            "Changes or renames a download profile. Only what is sent changes. ClipX asks \
             the user first.",
            object(
                {
                    let mut properties = profile_properties();
                    properties["profile"] = text("Name or id of the profile to change");
                    properties
                },
                &["profile"],
            ),
        ),
        spec(
            "select_profile",
            "Makes a profile the active one, used when a download names none.",
            object(json!({"profile": text("Name or id")}), &["profile"]),
        ),
        spec(
            "delete_profile",
            "Deletes a download profile. ClipX asks the user first.",
            object(json!({"profile": text("Name or id")}), &["profile"]),
        ),
        spec(
            "set_favorite",
            "Adds a download to the favorites or takes it out.",
            object(
                json!({"id": integer("Download id"), "favorite": flag("False to remove")}),
                &["id", "favorite"],
            ),
        ),
        spec(
            "remove_from_library",
            "Makes ClipX forget downloads. Their files stay on the computer. The user is \
             always asked first.",
            removal_parameters(),
        ),
        spec(
            "delete_media_files",
            "Moves the files of downloads to the system trash and removes them from the \
             library. Only when the user asks for the files to be deleted. The user is \
             always asked first.",
            removal_parameters(),
        ),
        spec(
            PLAN,
            "Shows the user the plan for a request that needs two or more operations, and \
             updates it. Send every step each time, with the same titles. Not for simple \
             requests.",
            object(
                json!({
                    "steps": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "title": {"type": "string"},
                                "status": choice(&[
                                    "pending", "in_progress", "completed", "failed",
                                    "cancelled", "skipped",
                                ]),
                                "id": text("The download or operation id doing this step, once known"),
                            },
                            "required": ["title"],
                        },
                    },
                }),
                &["steps"],
            ),
        ),
        spec(
            ASK,
            "Asks the user one question and waits for the answer. Not for permission to act.",
            object(
                json!({
                    "question": text("Short and specific"),
                    "options": texts("Up to 8 choices; leave out for an open question"),
                    "multiple": flag("True if several choices may be picked"),
                    "allow_custom": flag("False to accept only the choices"),
                }),
                &["question"],
            ),
        ),
        spec(
            SUGGEST,
            "Offers up to 3 next requests as buttons under your answer. Nothing runs until one \
             is clicked.",
            object(
                json!({
                    "suggestions": texts("Short requests, worded as the user would say them")
                }),
                &["suggestions"],
            ),
        ),
    ]
}

/// What create_profile and update_profile accept, with the values the editor offers.
fn removal_parameters() -> Value {
    object(
        json!({"ids": {
            "type": "array",
            "items": {"type": "integer"},
            "description": "Download ids, as list_downloads gives them",
        }}),
        &["ids"],
    )
}

fn profile_properties() -> Value {
    let text = |description: &str| json!({"type": "string", "description": description});
    let flag = || json!({"type": "boolean"});
    let numbers = |options: &[u32]| json!({"type": "integer", "enum": options});
    let choice = |options: &[&str]| json!({"type": "string", "enum": options});
    let formats: Vec<&str> = VIDEO_FORMAT_OPTIONS
        .iter()
        .chain(AUDIO_FORMAT_OPTIONS)
        .copied()
        .collect();
    json!({
        "name": text("The profile's name"),
        "media_type": choice(&["video", "audio"]),
        "format": choice(&formats),
        "max_height": numbers(RESOLUTION_OPTIONS),
        "fps_limit": numbers(FPS_OPTIONS),
        "video_codec": choice(VIDEO_CODEC_OPTIONS),
        "audio_codec": choice(AUDIO_CODEC_OPTIONS),
        "audio_bitrate": numbers(AUDIO_BITRATE_OPTIONS),
        "embed_metadata": flag(),
        "embed_thumbnail": flag(),
        "embed_chapters": flag(),
        "download_subtitles": flag(),
        "embed_subtitles": flag(),
        "subtitle_language": text("Codes such as en,pt-BR"),
        "filename_template": text("Such as {title} - {uploader}, without folders"),
        "duplicates": choice(&["skip", "keep_both", "replace"]),
        "priority": choice(&["low", "normal", "high"]),
        "quality_fallback": choice(&["best_within_limits", "ask", "cancel"]),
        "playlists": choice(&["open_custom", "download_all", "cancel"]),
    })
}

fn chosen<T: Copy>(
    args: &mut Args,
    name: &str,
    options: &[(&str, T)],
) -> Result<Option<T>, String> {
    let Some(value) = args.text(name)? else {
        return Ok(None);
    };
    options
        .iter()
        .find(|(option, _)| *option == value)
        .map(|(_, chosen)| Some(*chosen))
        .ok_or_else(|| {
            let options: Vec<_> = options.iter().map(|(option, _)| *option).collect();
            format!("{name} must be one of: {}", options.join(", "))
        })
}

fn profile_fields(args: &mut Args) -> Result<Box<ProfileFields>, String> {
    Ok(Box::new(ProfileFields {
        name: args.text("name")?,
        media_type: chosen(
            args,
            "media_type",
            &[
                ("video", ProfileMediaType::Video),
                ("audio", ProfileMediaType::Audio),
            ],
        )?,
        output_format: args.text("format")?,
        max_resolution: args.small("max_height")?,
        fps_limit: args.small("fps_limit")?,
        video_codec: args.text("video_codec")?,
        audio_codec: args.text("audio_codec")?,
        audio_bitrate: args.small("audio_bitrate")?,
        embed_metadata: args.flag("embed_metadata")?,
        embed_thumbnail: args.flag("embed_thumbnail")?,
        embed_chapters: args.flag("embed_chapters")?,
        download_subtitles: args.flag("download_subtitles")?,
        embed_subtitles: args.flag("embed_subtitles")?,
        subtitle_lang: args.text("subtitle_language")?,
        filename_template: args.text("filename_template")?,
        duplicate_behavior: chosen(
            args,
            "duplicates",
            &[
                ("skip", DuplicateBehavior::Skip),
                ("keep_both", DuplicateBehavior::KeepBoth),
                ("replace", DuplicateBehavior::Replace),
            ],
        )?,
        priority: chosen(
            args,
            "priority",
            &[
                ("low", DownloadPriority::Low),
                ("normal", DownloadPriority::Normal),
                ("high", DownloadPriority::High),
            ],
        )?,
        quality_fallback: chosen(
            args,
            "quality_fallback",
            &[
                ("best_within_limits", QualityFallback::BestWithinLimits),
                ("ask", QualityFallback::Ask),
                ("cancel", QualityFallback::Cancel),
            ],
        )?,
        playlist_behavior: chosen(
            args,
            "playlists",
            &[
                ("open_custom", PlaylistBehavior::OpenCustom),
                ("download_all", PlaylistBehavior::DownloadAll),
                ("cancel", PlaylistBehavior::Cancel),
            ],
        )?,
    }))
}

/// The arguments of a call, each taken once; whatever is left over was not allowed.
struct Args(Map<String, Value>);

impl Args {
    fn take(&mut self, name: &str) -> Option<Value> {
        self.0.remove(name).filter(|v| !v.is_null())
    }

    fn text(&mut self, name: &str) -> Result<Option<String>, String> {
        match self.take(name) {
            None => Ok(None),
            Some(Value::String(s)) if s.len() <= 4096 && !s.contains('\0') => Ok(Some(s)),
            Some(_) => Err(format!("{name} must be a string of up to 4096 bytes")),
        }
    }

    fn required(&mut self, name: &str) -> Result<String, String> {
        self.text(name)?
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| format!("{name} is required"))
    }

    fn integer(&mut self, name: &str) -> Result<Option<u64>, String> {
        self.take(name)
            .map(|v| {
                v.as_u64()
                    .ok_or_else(|| format!("{name} must be a whole number, zero or above"))
            })
            .transpose()
    }

    fn small(&mut self, name: &str) -> Result<Option<u32>, String> {
        self.integer(name)?
            .map(|n| u32::try_from(n).map_err(|_| format!("{name} is out of range")))
            .transpose()
    }

    fn number(&mut self, name: &str) -> Result<Option<f64>, String> {
        self.take(name)
            .map(|v| v.as_f64().ok_or_else(|| format!("{name} must be a number")))
            .transpose()
    }

    fn flag(&mut self, name: &str) -> Result<Option<bool>, String> {
        self.take(name)
            .map(|v| {
                v.as_bool()
                    .ok_or_else(|| format!("{name} must be a boolean"))
            })
            .transpose()
    }

    /// Distinct, non-empty single lines of up to `length` characters.
    fn lines(&mut self, name: &str, most: usize, length: usize) -> Result<Vec<String>, String> {
        let wrong = || format!("{name} must be up to {most} strings of {length} characters");
        let items = match self.take(name) {
            None => return Ok(Vec::new()),
            Some(Value::Array(items)) if items.len() <= most => items,
            Some(_) => return Err(wrong()),
        };
        let mut lines: Vec<String> = Vec::new();
        for item in items {
            let Value::String(line) = item else {
                return Err(wrong());
            };
            let line = line.trim().to_string();
            if line.chars().count() > length || line.chars().any(char::is_control) {
                return Err(wrong());
            }
            if !line.is_empty() && !lines.contains(&line) {
                lines.push(line);
            }
        }
        Ok(lines)
    }

    fn download_id(&mut self) -> Result<i64, String> {
        self.integer("id")?
            .and_then(|id| i64::try_from(id).ok())
            .filter(|id| *id > 0)
            .ok_or_else(|| "id must be a positive number".into())
    }

    fn finish(self) -> Result<(), String> {
        match self.0.keys().next() {
            Some(extra) => Err(format!("unknown argument: {extra}")),
            None => Ok(()),
        }
    }
}

/// A call whose arguments were checked.
#[derive(Debug)]
pub enum Action {
    ListDownloads {
        collection: Collection,
        query: String,
        limit: usize,
    },
    GetDownload(i64),
    WaitDownload(i64),
    WaitOperation(String),
    StartDownload(Box<NewDownload>),
    CancelDownload(i64),
    RetryDownload(i64),
    ListOperations,
    GetOperation(String),
    Media(Box<MediaRequest>),
    CancelOperation(String),
    ListProfiles,
    GetProfile(String),
    CreateProfile(Box<ProfileFields>),
    /// Profiles here are named as the model wrote them, a name or an id.
    UpdateProfile {
        profile: String,
        fields: Box<ProfileFields>,
    },
    SelectProfile(String),
    DeleteProfile(String),
    SetFavorite {
        id: i64,
        favorite: bool,
    },
    Ask(Question),
    Suggest(Vec<String>),
    /// As asked for; nothing runs until it is planned.
    Remove {
        ids: Vec<i64>,
        removal: Removal,
    },
    /// What the person is shown, and exactly what then runs.
    Removal {
        removal: Removal,
        items: Vec<PlannedItem>,
    },
}

pub fn parse(call: &ToolCall) -> Result<Action, String> {
    let Value::Object(map) = call.arguments.clone() else {
        return Err("the arguments were not a JSON object".into());
    };
    let mut args = Args(map);
    let action = match call.name.as_str() {
        "list_downloads" => Action::ListDownloads {
            collection: match args.text("collection")?.as_deref() {
                None | Some("all") => Collection::All,
                Some("favorites") => Collection::Favorites,
                Some("history") => Collection::History,
                Some(_) => return Err("collection must be all, favorites or history".into()),
            },
            query: args.text("query")?.unwrap_or_default().to_lowercase(),
            limit: args
                .integer("limit")?
                .unwrap_or(LIST_DEFAULT)
                .clamp(1, LIST_MAX) as usize,
        },
        "get_download" => Action::GetDownload(args.download_id()?),
        name @ ("remove_from_library" | "delete_media_files") => {
            let wanted = match args.take("ids") {
                Some(Value::Array(ids)) => ids,
                _ => return Err("ids must be a list of download ids".into()),
            };
            let mut ids = Vec::new();
            for id in &wanted {
                let id = id
                    .as_i64()
                    .filter(|id| *id > 0)
                    .ok_or("every id must be a positive whole number")?;
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            if ids.is_empty() || ids.len() > MAX_ITEMS {
                return Err(format!("give between 1 and {MAX_ITEMS} ids"));
            }
            let removal = if name == "delete_media_files" {
                Removal::File
            } else {
                Removal::Record
            };
            Action::Remove { ids, removal }
        }
        "list_profiles" => Action::ListProfiles,
        "get_profile" => Action::GetProfile(args.required("profile")?),
        "create_profile" => {
            let fields = profile_fields(&mut args)?;
            if fields.name.is_none() {
                return Err("name is required".into());
            }
            Action::CreateProfile(fields)
        }
        "update_profile" => {
            let profile = args.required("profile")?;
            let fields = profile_fields(&mut args)?;
            if *fields == ProfileFields::default() {
                return Err("say what to change".into());
            }
            Action::UpdateProfile { profile, fields }
        }
        "select_profile" => Action::SelectProfile(args.required("profile")?),
        "delete_profile" => Action::DeleteProfile(args.required("profile")?),
        "set_favorite" => Action::SetFavorite {
            id: args.download_id()?,
            favorite: args.flag("favorite")?.ok_or("favorite is required")?,
        },
        ASK => {
            let question = args.required("question")?;
            if question.chars().count() > 500 {
                return Err("question is too long".into());
            }
            let options = args.lines("options", OPTIONS_MAX, 120)?;
            let multiple = args.flag("multiple")?.unwrap_or(false);
            // A question without choices can only be answered in words.
            let custom = args.flag("allow_custom")?.unwrap_or(true) || options.is_empty();
            Action::Ask(Question {
                question,
                options,
                multiple,
                custom,
            })
        }
        SUGGEST => {
            let suggestions = args.lines("suggestions", SUGGESTIONS_MAX, 80)?;
            if suggestions.is_empty() {
                return Err("suggestions is required".into());
            }
            Action::Suggest(suggestions)
        }
        "wait_for_download" => Action::WaitDownload(args.download_id()?),
        "wait_for_operation" => Action::WaitOperation(args.required("id")?),
        "start_download" => Action::StartDownload(Box::new(NewDownload {
            url: args.required("url")?,
            kind: match args.text("kind")?.as_deref() {
                None => None,
                Some("video") => Some(MediaKind::Video),
                Some("audio") => Some(MediaKind::Audio),
                Some(_) => return Err("kind must be video or audio".into()),
            },
            max_height: match args.integer("max_height")? {
                None => None,
                Some(h @ 144..=4320) => Some(h as u32),
                Some(_) => return Err("max_height must be 144 to 4320".into()),
            },
            playlist: args.flag("playlist")?.unwrap_or(false),
            format: match args.text("format")? {
                Some(f) if !DOWNLOAD_FORMATS.contains(&f.as_str()) => {
                    return Err(format!(
                        "the download format must be one of: {}; for another one, download \
                         first and then use convert_media",
                        DOWNLOAD_FORMATS.join(", ")
                    ));
                }
                format => format,
            },
            video_codec: args.text("video_codec")?,
            audio_codec: args.text("audio_codec")?,
            audio_bitrate: args.small("audio_bitrate")?,
            fps_limit: args.small("fps_limit")?,
            priority: None,
            // A name or an id until the profiles are read.
            profile_id: args.text("profile")?,
        })),
        "cancel_download" => Action::CancelDownload(args.download_id()?),
        "retry_download" => Action::RetryDownload(args.download_id()?),
        "list_operations" => Action::ListOperations,
        "get_operation" => Action::GetOperation(args.required("id")?),
        "cancel_operation" => Action::CancelOperation(args.required("id")?),
        "convert_media" => Action::Media(Box::new(MediaRequest::Convert(NewConversion {
            input: PathBuf::from(args.required("input")?),
            format: args.required("format")?,
            resolution: args.text("resolution")?,
            fps: args.text("fps")?,
            video_codec: args.text("video_codec")?,
            audio_codec: args.text("audio_codec")?,
            video_bitrate: args.text("video_bitrate")?,
            audio_bitrate: args.text("audio_bitrate")?,
            quality: args
                .integer("quality")?
                .map(|q| u32::try_from(q).map_err(|_| "quality is out of range"))
                .transpose()?,
            remux_only: args.flag("remux_only")?,
            ..Default::default()
        }))),
        "compress_media" => Action::Media(Box::new(MediaRequest::Compress(NewCompression {
            input: PathBuf::from(args.required("input")?),
            mode: args.text("mode")?,
            target_size_mb: args.number("target_size_mb")?.map(|n| n as f32),
            resolution: args.text("resolution")?,
            fps: args.text("fps")?,
            ..Default::default()
        }))),
        "trim_media" => Action::Media(Box::new(MediaRequest::Trim(NewTrim {
            input: PathBuf::from(args.required("input")?),
            start_secs: args.number("start_secs")?.ok_or("start_secs is required")?,
            end_secs: args.number("end_secs")?.ok_or("end_secs is required")?,
            lossless: args.flag("lossless")?.unwrap_or(false),
            name: args.text("name")?,
        }))),
        _ => return Err("there is no such tool".into()),
    };
    // Read by the follower, not by the action.
    if crate::follow::STARTS.contains(&call.name.as_str()) {
        args.text("then")?;
    }
    args.finish()?;
    Ok(action)
}

/// What the person is asked to allow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Confirm {
    /// The tool's name.
    pub tool: String,
    /// The address or file it acts on.
    pub detail: String,
    /// It stops work that is under way.
    pub destructive: bool,
    /// The same was already done by a reply that was removed.
    pub repeated: bool,
    /// The records and files a removal would affect.
    pub removal: Option<(Removal, Vec<PlannedItem>)>,
}

/// What a tool did.
pub struct Outcome {
    pub content: String,
    pub ok: bool,
    pub target: Option<Target>,
}

impl Outcome {
    fn done(value: Value, target: Option<Target>) -> Self {
        let mut content = value.to_string();
        if content.len() > RESULT_LIMIT {
            let end = (0..=RESULT_LIMIT)
                .rev()
                .find(|&i| content.is_char_boundary(i))
                .unwrap_or(0);
            content.truncate(end);
            content.push_str("…(cut)");
        }
        Self {
            content,
            ok: true,
            target,
        }
    }

    /// The conversation itself provided the result.
    pub(crate) fn answered(value: Value) -> Self {
        Self::done(value, None)
    }

    pub(crate) fn failed(why: impl Into<String>) -> Self {
        Self {
            content: json!({ "error": why.into() }).to_string(),
            ok: false,
            target: None,
        }
    }
}

/// By id, or else by name without regard to case.
fn find_profile<'a>(profiles: &'a Profiles, wanted: &str) -> Result<&'a DownloadProfile, String> {
    if let Some(profile) = profiles.list.iter().find(|p| p.id == wanted) {
        return Ok(profile);
    }
    let name = wanted.trim().to_lowercase();
    let mut named = profiles
        .list
        .iter()
        .filter(|p| p.name.to_lowercase() == name);
    match (named.next(), named.next()) {
        (Some(profile), None) => Ok(profile),
        (Some(_), Some(_)) => Err("several profiles have that name; use the id".into()),
        _ => {
            let names: Vec<_> = profiles.list.iter().map(|p| p.name.as_str()).collect();
            Err(format!(
                "there is no such profile; the profiles are: {}",
                names.join(", ")
            ))
        }
    }
}

fn media_type(profile: &DownloadProfile) -> &'static str {
    match profile.media_type {
        ProfileMediaType::Audio => "audio",
        ProfileMediaType::Video => "video",
    }
}

/// What a profile prefers. Folders stay on this computer.
fn profile_view(p: &DownloadProfile, active: bool) -> Value {
    json!({
        "id": p.id,
        "name": p.name,
        "active": active,
        "media_type": media_type(p),
        "format": p.output_format,
        "max_height": p.max_resolution,
        "fps_limit": p.fps_limit,
        "video_codec": p.video_codec,
        "audio_codec": p.audio_codec,
        "audio_bitrate": p.audio_bitrate,
        "embed_metadata": p.embed_metadata,
        "embed_thumbnail": p.embed_thumbnail,
        "embed_chapters": p.embed_chapters,
        "download_subtitles": p.download_subtitles,
        "embed_subtitles": p.embed_subtitles,
        "subtitle_language": p.subtitle_lang,
        "priority": format!("{:?}", p.priority).to_lowercase(),
        "filename_template": p.filename_template,
        "duplicates": format!("{:?}", p.duplicate_behavior),
        "quality_fallback": format!("{:?}", p.quality_fallback),
        "playlists": format!("{:?}", p.playlist_behavior),
        "own_folder": !p.use_default_folder,
        "note": "0 and auto mean no limit or preference",
    })
}

/// Reads until the work is no longer busy, or the limit passes and it still is.
fn wait<T>(cancel: &AtomicBool, mut read: impl FnMut() -> (T, bool)) -> Result<T, String> {
    let started = Instant::now();
    loop {
        let (value, busy) = read();
        if !busy || started.elapsed() >= WAIT_LIMIT {
            return Ok(value);
        }
        if cancel.load(Ordering::Relaxed) {
            return Err("the user stopped waiting; the work itself goes on".into());
        }
        thread::sleep(WAIT_POLL);
    }
}

fn download_view(download: &Download) -> Value {
    let job = &download.job;
    let mut view = json!({
        "id": job.id,
        "name": job.name,
        "state": format!("{:?}", job.state).to_lowercase(),
        "kind": if job.media_kind() == MediaKind::Audio { "audio" } else { "video" },
        "url": redact_sensitive(&job.url),
        "favorite": job.favorite,
    });
    if let Some(progress) = &download.progress {
        view["percent"] = json!((progress.fraction * 100.).round());
    }
    if !job.output.is_empty() {
        view["format"] = json!(job.output);
    }
    // What the chosen source stream is, so a request can be checked against it.
    if job.media_kind() != MediaKind::Audio {
        if let Some(height) = job.meta.height {
            view["height"] = json!(height);
        }
        if !job.meta.video_codec.is_empty() {
            view["video_codec"] = json!(job.meta.video_codec);
        }
        if !job.meta.audio_codec.is_empty() {
            view["audio_codec"] = json!(job.meta.audio_codec);
        }
    }
    if !job.playlist_files.is_empty() {
        let files: Vec<_> = job
            .playlist_files
            .iter()
            .take(PLAYLIST_FILES)
            .map(|item| &item.file)
            .collect();
        view["playlist_files"] = json!(files);
    }
    if job.state == State::Completed && !job.file.as_os_str().is_empty() {
        view["file"] = json!(job.file);
        view["file_missing"] = json!(job.missing());
    }
    if !job.error.is_empty() {
        view["error"] = json!(redact_sensitive(&job.error));
    }
    if let Some(bytes) = job.size_bytes() {
        view["size_bytes"] = json!(bytes);
    }
    if let Some(seconds) = job.meta.duration {
        view["duration_seconds"] = json!(seconds);
    }
    view
}

fn operation_view(operation: &Operation) -> Value {
    json!({
        "id": operation.id,
        "kind": operation.kind.prefix(),
        "state": format!("{:?}", operation.state).to_lowercase(),
        "input": operation.input,
        "output": operation.output,
        "percent": (operation.progress * 100.).round(),
        "error": operation.error.as_deref().map(redact_sensitive),
    })
}

fn download_error(error: DownloadError) -> String {
    match error {
        DownloadError::InvalidRequest(why)
        | DownloadError::Conflict(why)
        | DownloadError::Unprocessable(why) => why,
        DownloadError::ForbiddenDestination => "that address is not allowed".into(),
        DownloadError::NotFound => "there is no such download".into(),
        DownloadError::Busy => "too many requests; try again shortly".into(),
        DownloadError::TimedOut => "the lookup took too long".into(),
        DownloadError::Unavailable => "the download engine is not available".into(),
    }
}

fn media_error(error: MediaError) -> String {
    match error {
        MediaError::InvalidRequest(why)
        | MediaError::Conflict(why)
        | MediaError::Unprocessable(why) => why,
        MediaError::ForbiddenPath => {
            "that file is not in a folder ClipX may read; the user can attach it instead".into()
        }
        MediaError::NotFound => "there is no such operation".into(),
        MediaError::Busy => "too many operations at once; try again shortly".into(),
        MediaError::Unavailable => "the media engine is not available".into(),
    }
}

/// The services the tools act through.
#[derive(Clone)]
pub struct Toolbox {
    pub downloads: Arc<dyn Downloads>,
    pub media: Arc<dyn MediaOperations>,
    /// Identifies this run of the application in [`Target::Operation`].
    pub run: u64,
    /// `None` where profiles cannot be changed.
    pub editor: Option<Arc<dyn ProfileEditor>>,
}

impl Toolbox {
    fn profile_name(&self, wanted: &str) -> String {
        let profiles = self.downloads.profiles();
        find_profile(&profiles, wanted).map_or_else(|_| wanted.to_string(), |p| p.name.clone())
    }

    /// Makes the change and waits until downloads see it.
    fn change_profile(&self, change: ProfileChange) -> Outcome {
        let Some(editor) = &self.editor else {
            return Outcome::failed("profiles cannot be changed here");
        };
        let before = self.downloads.profiles();
        let id = match editor.change(change.clone()) {
            Ok(id) => id,
            Err(why) => return Outcome::failed(why),
        };
        let started = Instant::now();
        let after = loop {
            let now = self.downloads.profiles();
            let seen = match &change {
                ProfileChange::Create(_) => now.list.iter().any(|p| p.id == id),
                ProfileChange::Select(_) => now.active == id,
                ProfileChange::Delete(_) => now.list.iter().all(|p| p.id != id),
                ProfileChange::Update { .. } => {
                    let shown = |p: &Profiles| p.list.iter().find(|p| p.id == id).cloned();
                    shown(&now) != shown(&before)
                }
            };
            if seen || started.elapsed() >= PROFILE_WAIT {
                break now;
            }
            thread::sleep(Duration::from_millis(20));
        };
        match after.list.iter().find(|p| p.id == id) {
            Some(p) => Outcome::done(profile_view(p, p.id == after.active), None),
            None => Outcome::done(json!({"deleted": id, "active": after.active}), None),
        }
    }

    /// Fixes what a removal acts on, before the person is asked about it. Every record
    /// must qualify, or nothing is asked. Blocking.
    pub fn prepare(&self, action: Action) -> Result<Action, String> {
        let Action::Remove { ids, removal } = action else {
            return Ok(action);
        };
        let items = ids
            .into_iter()
            .map(|id| {
                let download = self
                    .downloads
                    .get(id)
                    .ok_or(RemovalError::NotFound)
                    .and_then(|d| PlannedItem::new(&d.job, removal));
                download.map_err(|why| format!("download {id}: {why}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Action::Removal { removal, items })
    }

    /// What to ask before running `action`, or `None` for one that only reads.
    pub fn confirmation(&self, action: &Action) -> Option<Confirm> {
        let download = |id: i64| {
            self.downloads
                .get(id)
                .map_or_else(|| format!("#{id}"), |d| d.job.name)
        };
        let operation = |id: &str| {
            self.media.get(id).map_or_else(
                || id.to_string(),
                |o| format!("{id} · {}", o.input.display()),
            )
        };
        let mut planned = None;
        let (tool, detail, destructive) = match action {
            Action::ListDownloads { .. }
            | Action::GetDownload(_)
            | Action::WaitDownload(_)
            | Action::WaitOperation(_)
            | Action::ListProfiles
            | Action::GetProfile(_)
            | Action::Ask(_)
            | Action::Suggest(_)
            | Action::ListOperations
            | Action::GetOperation(_) => return None,
            Action::CreateProfile(fields) => (
                "create_profile",
                fields.name.clone().unwrap_or_default(),
                false,
            ),
            Action::SelectProfile(wanted) => ("select_profile", self.profile_name(wanted), false),
            // Both lose settings, so they are asked about whatever the preferences say.
            Action::UpdateProfile { profile, fields } => {
                let detail = format!("{} — {}", self.profile_name(profile), fields.summary());
                ("update_profile", detail, true)
            }
            Action::DeleteProfile(wanted) => ("delete_profile", self.profile_name(wanted), true),
            Action::StartDownload(r) => {
                let mut detail = r.url.clone();
                if let Some(format) = &r.format {
                    detail = format!("{detail} → {format}");
                }
                if let Some(wanted) = &r.profile_id {
                    let profiles = self.downloads.profiles();
                    let name = find_profile(&profiles, wanted)
                        .map_or(wanted.as_str(), |p| p.name.as_str());
                    detail = format!("{detail} · {name}");
                }
                ("start_download", detail, false)
            }
            Action::Remove { .. } => return None,
            Action::Removal { removal, items } => {
                planned = Some((*removal, items.clone()));
                let tool = match removal {
                    Removal::Record => "remove_from_library",
                    Removal::File => "delete_media_files",
                };
                let names: Vec<_> = items.iter().map(|i| i.name.as_str()).collect();
                // Always asked, whatever the preferences say.
                (tool, names.join(", "), true)
            }
            Action::SetFavorite { id, .. } => ("set_favorite", download(*id), false),
            Action::CancelDownload(id) => ("cancel_download", download(*id), true),
            Action::RetryDownload(id) => ("retry_download", download(*id), false),
            Action::CancelOperation(id) => ("cancel_operation", operation(id), true),
            Action::Media(request) => match request.as_ref() {
                MediaRequest::Convert(r) => (
                    "convert_media",
                    format!("{} → {}", r.input.display(), r.format),
                    false,
                ),
                MediaRequest::Compress(r) => {
                    ("compress_media", r.input.display().to_string(), false)
                }
                MediaRequest::Trim(r) => (
                    "trim_media",
                    format!("{} ({}–{} s)", r.input.display(), r.start_secs, r.end_secs),
                    false,
                ),
            },
        };
        Some(Confirm {
            tool: tool.into(),
            detail,
            destructive,
            repeated: false,
            removal: planned,
        })
    }

    pub(crate) fn status(&self, target: &Target) -> Status {
        match target {
            Target::Download(id) => {
                let Some(download) = self.downloads.get(*id) else {
                    return Status::Gone;
                };
                let state = match download.job.state {
                    // A retry that is already scheduled is not an ending.
                    State::Failed if download.job.retry_in_secs.is_some() => return Status::Busy,
                    State::Completed => CardState::Done,
                    State::Failed => CardState::Failed,
                    State::Cancelled => CardState::Cancelled,
                    State::Interrupted => CardState::Paused,
                    // A pause is the user's own doing.
                    _ => return Status::Busy,
                };
                Status::Ended {
                    title: download.job.name.clone(),
                    state,
                    details: download_view(&download),
                }
            }
            Target::Operation { id, run } => {
                let Some(operation) = (*run == self.run).then(|| self.media.get(id)).flatten()
                else {
                    return Status::Gone;
                };
                if !operation.state.finished() {
                    return Status::Busy;
                }
                let file = operation.output.as_ref().unwrap_or(&operation.input);
                Status::Ended {
                    title: file
                        .file_name()
                        .map_or_else(|| id.clone(), |n| n.to_string_lossy().into_owned()),
                    state: match operation.state {
                        OperationState::Completed => CardState::Done,
                        OperationState::Cancelled => CardState::Cancelled,
                        _ => CardState::Failed,
                    },
                    details: operation_view(&operation),
                }
            }
        }
    }

    /// The state of known work and why it failed, if it did.
    pub fn outcome(&self, target: &Target) -> Option<(CardState, String)> {
        let state = self.work(target)?;
        let error = match target {
            Target::Download(id) => self.downloads.get(*id).map(|d| d.job.error),
            Target::Operation { .. } => None,
        };
        Some((state, redact_sensitive(&error.unwrap_or_default())))
    }

    /// Where a download or operation stands, while it is still known.
    pub(crate) fn work(&self, target: &Target) -> Option<CardState> {
        match self.status(target) {
            Status::Busy => Some(CardState::Running),
            Status::Gone => None,
            Status::Ended { state, .. } => Some(state),
        }
    }

    /// Runs a checked call. Blocking; `granted` are the files the user attached, and
    /// `cancel` ends a wait without touching the work waited for.
    pub fn execute(&self, action: Action, granted: &[PathBuf], cancel: &AtomicBool) -> Outcome {
        let downloaded = |result: Result<Download, DownloadError>| match result {
            Ok(d) => Outcome::done(download_view(&d), Some(Target::Download(d.job.id))),
            Err(e) => Outcome::failed(download_error(e)),
        };
        let processed = |result: Result<Operation, MediaError>| match result {
            Ok(o) => Outcome::done(
                operation_view(&o),
                Some(Target::Operation {
                    id: o.id.clone(),
                    run: self.run,
                }),
            ),
            Err(e) => Outcome::failed(media_error(e)),
        };
        match action {
            Action::ListDownloads {
                collection,
                query,
                limit,
            } => {
                let found = self
                    .downloads
                    .search(collection, &FilterState::default(), &query);
                let items: Vec<_> = found.iter().take(limit).map(download_view).collect();
                Outcome::done(json!({"total": found.len(), "items": items}), None)
            }
            Action::Remove { .. } => Outcome::failed("the removal was not confirmed"),
            Action::Removal { removal, items } => {
                let (mut removed, mut failed) = (Vec::new(), Vec::new());
                for item in items {
                    let (id, name) = (item.id, item.name.clone());
                    let done = if cancel.load(Ordering::Relaxed) {
                        Err("stopped by the user".to_string())
                    } else {
                        block_on(self.downloads.remove_media(item, removal))
                            .map_err(|why| why.to_string())
                    };
                    match done {
                        Ok(()) => removed.push(json!({"id": id, "name": name})),
                        Err(why) => failed.push(json!({"id": id, "name": name, "error": why})),
                    }
                }
                let value = json!({
                    "removed": removed,
                    "failed": failed,
                    "files_kept": removal == Removal::Record,
                });
                if removed.is_empty() {
                    Outcome {
                        content: value.to_string(),
                        ok: false,
                        target: None,
                    }
                } else {
                    Outcome::done(value, None)
                }
            }
            Action::GetDownload(id) => {
                downloaded(self.downloads.get(id).ok_or(DownloadError::NotFound))
            }
            Action::WaitDownload(id) => {
                let found = wait(cancel, || {
                    let download = self.downloads.get(id);
                    let busy = download.as_ref().is_some_and(|d| {
                        matches!(d.job.state, State::Queued) || d.job.state.running()
                    });
                    (download, busy)
                });
                match found {
                    Ok(d) => Outcome {
                        target: None,
                        ..downloaded(d.ok_or(DownloadError::NotFound))
                    },
                    Err(why) => Outcome::failed(why),
                }
            }
            Action::WaitOperation(id) => {
                let found = wait(cancel, || {
                    let operation = self.media.get(&id);
                    let busy = operation.as_ref().is_some_and(|o| !o.state.finished());
                    (operation, busy)
                });
                match found {
                    Ok(o) => Outcome {
                        target: None,
                        ..processed(o.ok_or(MediaError::NotFound))
                    },
                    Err(why) => Outcome::failed(why),
                }
            }
            Action::StartDownload(mut request) => {
                if let Some(wanted) = &request.profile_id {
                    match find_profile(&self.downloads.profiles(), wanted) {
                        Ok(profile) => request.profile_id = Some(profile.id.clone()),
                        Err(why) => return Outcome::failed(why),
                    }
                }
                downloaded(block_on(self.downloads.start(*request)))
            }
            Action::ListProfiles => {
                let profiles = self.downloads.profiles();
                let items: Vec<_> = profiles
                    .list
                    .iter()
                    .map(|p| {
                        json!({
                            "id": p.id,
                            "name": p.name,
                            "active": p.id == profiles.active,
                            "media_type": media_type(p),
                            "format": p.output_format,
                        })
                    })
                    .collect();
                Outcome::done(json!({ "profiles": items }), None)
            }
            Action::GetProfile(wanted) => {
                let profiles = self.downloads.profiles();
                match find_profile(&profiles, &wanted) {
                    Ok(p) => Outcome::done(profile_view(p, p.id == profiles.active), None),
                    Err(why) => Outcome::failed(why),
                }
            }
            Action::CreateProfile(fields) => self.change_profile(ProfileChange::Create(fields)),
            Action::UpdateProfile { profile, fields } => {
                match find_profile(&self.downloads.profiles(), &profile) {
                    Ok(p) => self.change_profile(ProfileChange::Update {
                        profile: p.id.clone(),
                        fields,
                    }),
                    Err(why) => Outcome::failed(why),
                }
            }
            Action::SelectProfile(wanted) => {
                match find_profile(&self.downloads.profiles(), &wanted) {
                    Ok(p) => self.change_profile(ProfileChange::Select(p.id.clone())),
                    Err(why) => Outcome::failed(why),
                }
            }
            Action::DeleteProfile(wanted) => {
                match find_profile(&self.downloads.profiles(), &wanted) {
                    Ok(p) => self.change_profile(ProfileChange::Delete(p.id.clone())),
                    Err(why) => Outcome::failed(why),
                }
            }
            Action::SetFavorite { id, favorite } => Outcome {
                target: None,
                ..downloaded(block_on(self.downloads.set_favorite(id, favorite)))
            },
            Action::Ask(_) | Action::Suggest(_) => {
                Outcome::failed("this is answered in the conversation")
            }
            Action::CancelDownload(id) => downloaded(block_on(self.downloads.cancel(id))),
            Action::RetryDownload(id) => downloaded(block_on(self.downloads.retry(id))),
            Action::ListOperations => {
                let items: Vec<_> = self
                    .media
                    .list()
                    .iter()
                    .take(LIST_MAX as usize)
                    .map(operation_view)
                    .collect();
                Outcome::done(json!({ "items": items }), None)
            }
            Action::GetOperation(id) => processed(self.media.get(&id).ok_or(MediaError::NotFound)),
            Action::CancelOperation(id) => processed(block_on(self.media.cancel(id))),
            Action::Media(request) => processed(block_on(
                self.media.start_granted(*request, granted.to_vec()),
            )),
        }
    }
}
