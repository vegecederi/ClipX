//! Streaming, the tool loop and history, against a local server and stand-in services.

use super::{
    agent::{Event, Options, run},
    chat::{Notice, Target, ToolCall, Turn},
    history::{Conversation, Store},
    tools::{self, Toolbox},
    *,
};
use clipx_core::{
    Job,
    downloads::*,
    library::{Collection, FilterState},
    media_ops::*,
};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex, atomic::AtomicBool},
    thread::JoinHandle,
};

/// Answers one request per body, in order, and returns what each request sent.
fn server(bodies: Vec<String>) -> (String, JoinHandle<Vec<Value>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        bodies
            .into_iter()
            .map(|body| {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = Vec::new();
                let mut buffer = [0; 4096];
                let sent = loop {
                    let n = stream.read(&mut buffer).unwrap();
                    request.extend_from_slice(&buffer[..n]);
                    let text = String::from_utf8_lossy(&request).into_owned();
                    let Some((head, rest)) = text.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let length: usize = head
                        .to_ascii_lowercase()
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length:")?.trim().parse().ok())
                        .unwrap_or(0);
                    if rest.len() >= length || n == 0 {
                        break serde_json::from_str(rest).unwrap_or(Value::Null);
                    }
                };
                write!(
                    stream,
                    "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
                sent
            })
            .collect()
    });
    (url, handle)
}

fn events(list: &[Value]) -> String {
    list.iter().map(|e| format!("data: {e}\n\n")).collect()
}

fn says(text: &str) -> String {
    events(&[
        json!({"choices":[{"delta":{"content": text}}]}),
        json!({"choices":[{"delta":{}, "finish_reason":"stop"}]}),
    ])
}

fn asks(name: &str, arguments: Value) -> String {
    let arguments = arguments.to_string();
    let (first, rest) = arguments.split_at(arguments.len() / 2);
    events(&[
        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":name,"arguments":first}}]}}]}),
        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":rest}}]}}]}),
        json!({"choices":[{"delta":{}, "finish_reason":"tool_calls"}]}),
    ])
}

fn job(id: i64) -> Download {
    let mut job = Job {
        id,
        name: "Video".into(),
        url: "https://example.com/v".into(),
        ..Default::default()
    };
    job.state = clipx_core::State::Downloading;
    Download {
        job,
        progress: None,
    }
}

#[derive(Default)]
struct Fake(Mutex<Vec<String>>);

impl Fake {
    fn did(&self, what: String) -> DownloadFuture {
        self.0.lock().unwrap().push(what);
        Box::pin(async { Ok(job(7)) })
    }
    fn log(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

impl Downloads for Fake {
    fn list(&self) -> Vec<Download> {
        vec![job(7)]
    }
    fn get(&self, id: i64) -> Option<Download> {
        (id == 7).then(|| job(7))
    }
    fn profiles(&self) -> Profiles {
        Profiles {
            list: clipx_core::profiles::builtin_profiles(),
            active: clipx_core::profiles::default_profile_id(),
        }
    }
    fn start(&self, r: NewDownload) -> DownloadFuture {
        if let Some(profile) = &r.profile_id {
            self.0.lock().unwrap().push(format!("profile {profile}"));
        }
        self.did(format!("start {}", r.url))
    }
    fn cancel(&self, id: i64) -> DownloadFuture {
        self.did(format!("cancel {id}"))
    }
    fn retry(&self, id: i64) -> DownloadFuture {
        self.did(format!("retry {id}"))
    }
    fn search(&self, _: Collection, _: &FilterState, _: &str) -> Vec<Download> {
        Downloads::list(self)
    }
    fn set_favorite(&self, id: i64, _: bool) -> DownloadFuture {
        self.did(format!("favorite {id}"))
    }
    fn remove_from_history(&self, id: i64) -> DownloadFuture {
        self.did(format!("forget {id}"))
    }
    fn subscribe(&self) -> Box<dyn DownloadEvents> {
        unimplemented!()
    }
}

impl MediaOperations for Fake {
    fn list(&self) -> Vec<Operation> {
        Vec::new()
    }
    fn get(&self, _: &str) -> Option<Operation> {
        None
    }
    fn start(&self, _: MediaRequest) -> OperationFuture {
        Box::pin(async { Err(MediaError::ForbiddenPath) })
    }
    fn cancel(&self, _: String) -> OperationFuture {
        Box::pin(async { Err(MediaError::NotFound) })
    }
    fn dismiss(&self, _: &str) {}
    fn subscribe(&self) -> Box<dyn OperationEvents> {
        unimplemented!()
    }
}

/// Runs one message against a compatible server, answering every confirmation with `allow`.
fn converse(
    message: &str,
    replies: Vec<String>,
    confirm_actions: bool,
    allow: bool,
) -> (Conversation, Arc<Fake>, Vec<Value>, usize) {
    let (url, sent) = server(replies);
    let provider = connect(AiProvider::OpenAiCompatible, &url, None).unwrap();
    let fake = Arc::new(Fake::default());
    let toolbox = Toolbox {
        downloads: fake.clone(),
        media: fake.clone(),
        run: 1,
        editor: None,
    };
    let options = Options {
        provider: AiProvider::OpenAiCompatible,
        model: "m".into(),
        instructions: String::new(),
        temperature: None,
        max_output_tokens: None,
        confirm_actions,
    };
    let mut conversation = Conversation::default();
    conversation.turns.push(Turn::User {
        text: message.into(),
        attachments: Vec::new(),
    });
    let mut asked = 0;
    run(
        provider.as_ref(),
        &options,
        &mut conversation,
        &toolbox,
        &mut |event| {
            if let Event::Confirm { reply, .. } = event {
                asked += 1;
                reply.send(allow).unwrap();
            }
        },
        &AtomicBool::new(false),
    );
    (conversation, fake, sent.join().unwrap(), asked)
}

#[test]
fn a_tool_result_goes_back_to_the_model_which_then_answers() {
    let (conversation, fake, sent, asked) = converse(
        "get https://example.com/v",
        vec![
            asks("start_download", json!({"url":"https://example.com/v"})),
            says("Started."),
        ],
        false,
        false,
    );
    assert_eq!(asked, 0);
    assert_eq!(fake.log(), ["start https://example.com/v"]);
    let Turn::Results(results) = &conversation.turns[2] else {
        panic!("{:?}", conversation.turns)
    };
    assert_eq!(results[0].target, Some(Target::Download(7)));
    assert!(matches!(&conversation.turns[3], Turn::Assistant { text, .. } if text == "Started."));
    let messages = sent[1]["messages"].as_array().unwrap();
    assert_eq!(messages.last().unwrap()["role"], "tool");
    assert_eq!(messages.last().unwrap()["tool_call_id"], "c1");
}

#[test]
fn declined_and_destructive_actions_do_not_run() {
    // Cancelling is confirmed even with confirmations turned off.
    let (conversation, fake, _, asked) = converse(
        "cancel it",
        vec![asks("cancel_download", json!({"id":7})), says("Kept.")],
        false,
        false,
    );
    assert_eq!(asked, 1);
    assert!(fake.log().is_empty());
    assert!(matches!(&conversation.turns[2], Turn::Results(r) if !r[0].ok));
}

#[test]
fn an_address_the_user_never_typed_is_confirmed() {
    let (_, fake, _, asked) = converse(
        "list my downloads",
        vec![
            asks(
                "start_download",
                json!({"url":"https://evil.example/?leak=1"}),
            ),
            says("No."),
        ],
        false,
        false,
    );
    assert_eq!(asked, 1);
    assert!(fake.log().is_empty());
}

#[test]
fn a_model_stuck_calling_tools_is_stopped() {
    let replies = (0..14).map(|_| asks("list_downloads", json!({}))).collect();
    let (conversation, _, _, _) = converse("loop", replies, true, true);
    assert!(matches!(
        conversation.turns.last(),
        Some(Turn::Assistant {
            notice: Some(Notice::ToolLimit),
            ..
        })
    ));
}

#[test]
fn arguments_are_checked_before_anything_runs() {
    let call = |name: &str, arguments: Value| ToolCall {
        id: "1".into(),
        name: name.into(),
        arguments,
    };
    for (name, arguments) in [
        ("run_command", json!({"command":"rm -rf /"})),
        (
            "start_download",
            json!({"url":"https://a.example", "args":"--exec"}),
        ),
        ("start_download", json!({})),
        ("cancel_download", json!({"id":-1})),
        ("cancel_download", json!("7")),
        (
            "trim_media",
            json!({"input":"/a.mp4", "start_secs":"0", "end_secs":1}),
        ),
    ] {
        assert!(
            tools::parse(&call(name, arguments.clone())).is_err(),
            "{name} {arguments}"
        );
    }
    assert!(tools::parse(&call("get_download", json!({"id":7}))).is_ok());
}

#[test]
fn an_anthropic_reply_keeps_its_reasoning_for_the_next_request() {
    let stream = events(&[
        json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig"}}),
        json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}),
        json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Hi"}}),
        json!({"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"t1","name":"list_operations","input":{}}}),
        json!({"type":"message_delta","delta":{"stop_reason":"tool_use"}}),
        json!({"type":"message_stop"}),
    ]);
    let (url, sent) = server(vec![stream]);
    let client = http::Client::new(&url, false).unwrap();
    let provider = providers::build(AiProvider::Anthropic, client, Secret::new("k")).unwrap();
    let specs = tools::specs();
    let mut heard = String::new();
    let reply = provider
        .chat(
            &chat::Request {
                model: "claude-opus-5-6",
                system: "s",
                history: &[],
                tools: &specs,
                temperature: Some(0.5),
                max_output_tokens: None,
            },
            &mut |t| heard.push_str(t),
            &AtomicBool::new(false),
        )
        .unwrap();
    assert_eq!(heard, "Hi");
    assert_eq!(reply.calls[0].arguments, json!({}));
    assert_eq!(reply.raw[0]["signature"], "sig");
    let sent = sent.join().unwrap().remove(0);
    assert!(sent.get("temperature").is_none());
    assert_eq!(sent["fallbacks"], "default");
}

#[test]
fn every_other_stream_is_read() {
    let ask = |provider, stream: String| {
        let (url, sent) = server(vec![stream]);
        let client = http::Client::new(&url, false).unwrap();
        let provider = providers::build(provider, client, Secret::new("k")).unwrap();
        let mut heard = String::new();
        let reply = provider.chat(
            &chat::Request {
                model: "m",
                system: "s",
                history: &[],
                tools: &[],
                temperature: None,
                max_output_tokens: None,
            },
            &mut |t| heard.push_str(t),
            &AtomicBool::new(false),
        );
        sent.join().unwrap();
        (heard, reply)
    };
    let call = json!({"type":"function_call","call_id":"c","name":"n","arguments":"{}"});
    let (heard, reply) = ask(
        AiProvider::OpenAi,
        events(&[
            json!({"type":"response.output_text.delta","delta":"a"}),
            json!({"type":"response.output_item.done","item":call}),
            json!({"type":"response.completed"}),
        ]),
    );
    assert_eq!(
        (heard.as_str(), reply.unwrap().calls[0].id.as_str()),
        ("a", "c")
    );
    let (heard, reply) = ask(
        AiProvider::Gemini,
        events(&[json!({"candidates":[{"content":{"parts":[
            {"text":"b"}, {"functionCall":{"name":"n","args":{}},"thoughtSignature":"x"}
        ]},"finishReason":"STOP"}]})]),
    );
    let reply = reply.unwrap();
    assert_eq!((heard.as_str(), reply.calls.len()), ("b", 1));
    assert_eq!(reply.raw[1]["thoughtSignature"], "x");
    let (heard, reply) = ask(
        AiProvider::Ollama,
        format!(
            "{}\n{}\n",
            json!({"message":{"content":"c"}}),
            json!({"done":true})
        ),
    );
    assert_eq!(heard, "c");
    assert!(reply.is_ok());
    // A stream that just ends is not a finished reply.
    let (_, reply) = ask(
        AiProvider::OpenAiCompatible,
        events(&[json!({"choices":[{"delta":{"content":"d"}}]})]),
    );
    assert_eq!(reply.unwrap_err(), Error::BadResponse);
}

#[test]
fn only_models_that_can_chat_and_call_tools_are_listed() {
    for id in ["gpt-5.6", "o4-mini", "ft:gpt-4.1:me"] {
        assert!(verified_by_name(AiProvider::OpenAi, id), "{id}");
    }
    for id in [
        "text-embedding-3-large",
        "gpt-image-1",
        "gpt-4o-mini-tts",
        "gpt-4o-realtime-preview",
        "whisper-1",
        "sora-2",
        "davinci-002",
        "gpt-3.5-turbo-instruct",
    ] {
        assert!(!verified_by_name(AiProvider::OpenAi, id), "{id}");
    }
    let listed = json!({"data":[
        {"id":"with-tools","supported_parameters":["tools"]},
        {"id":"without","supported_parameters":["temperature"]},
        {"id":"painter","architecture":{"output_modalities":["image"]}},
        {"id":"nomic-embed-text"},
        {"id":"unknown"},
    ]});
    let (url, sent) = server(vec![listed.to_string()]);
    let provider = connect(AiProvider::OpenAiCompatible, &url, None).unwrap();
    let models: Vec<_> = provider
        .models()
        .unwrap()
        .into_iter()
        .map(|m| (m.id, m.verified))
        .collect();
    assert_eq!(
        models,
        [
            ("unknown".to_string(), false),
            ("with-tools".to_string(), true)
        ]
    );
    sent.join().unwrap();
}

#[test]
fn context_errors_are_recognised() {
    assert_eq!(
        http::explain("Prompt is too long: 300000 tokens"),
        Some(Error::ContextTooLong)
    );
    assert_eq!(
        http::explain("llama3 does not support tools"),
        Some(Error::ToolsUnsupported)
    );
    assert_eq!(http::explain("bad request"), None);
}

#[test]
fn history_survives_a_restart_and_can_be_deleted() {
    let dir = std::env::temp_dir().join(format!("clipx-history-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = Store::new(&dir);
    let conversation = Conversation {
        id: 5,
        system: "s".into(),
        turns: vec![Turn::User {
            text: String::new(),
            attachments: vec!["/videos/clip.mp4".into()],
        }],
        ..Default::default()
    };
    store.save(&conversation).unwrap();
    std::fs::write(dir.join("clippy/9.json"), "damaged").unwrap();
    assert_eq!(store.load(), std::slice::from_ref(&conversation));
    assert_eq!(conversation.title().as_deref(), Some("clip.mp4"));
    store.delete(5).unwrap();
    assert!(store.load().is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_call_left_open_is_answered_before_the_next_request() {
    let mut conversation = Conversation::default();
    conversation.turns.push(Turn::Assistant {
        text: String::new(),
        calls: vec![ToolCall {
            id: "1".into(),
            name: "list_downloads".into(),
            arguments: json!({}),
        }],
        raw: None,
        notice: None,
    });
    conversation.repair();
    conversation.repair();
    assert_eq!(conversation.turns.len(), 2);
    assert!(matches!(&conversation.turns[1], Turn::Results(r) if r[0].call_id == "1"));
}

#[test]
fn the_requested_format_reaches_the_download_and_waiting_reports_the_real_state() {
    use crate::tools::{self, Action};
    let call = |name: &str, arguments: Value| {
        tools::parse(&ToolCall {
            id: "c".into(),
            name: name.into(),
            arguments,
        })
    };
    let Ok(Action::StartDownload(request)) = call(
        "start_download",
        json!({"url":"https://example.com/v","format":"flac","video_codec":"h264","fps_limit":30}),
    ) else {
        panic!("not a download");
    };
    assert_eq!(request.format.as_deref(), Some("flac"));
    assert_eq!(request.video_codec.as_deref(), Some("h264"));
    assert_eq!(request.fps_limit, Some(30));
    // What the engine cannot write by itself is left to the converter.
    let refused = call(
        "start_download",
        json!({"url":"https://example.com/v","format":"webm"}),
    );
    assert!(refused.unwrap_err().contains("convert_media"));

    let fake = Arc::new(Fake::default());
    let toolbox = Toolbox {
        downloads: fake.clone(),
        media: fake,
        run: 1,
        editor: None,
    };
    let wait = call("wait_for_download", json!({"id":7})).unwrap();
    assert!(toolbox.confirmation(&wait).is_none());
    // The fake download never ends: stopping the reply ends the wait without a result.
    let cancel = std::sync::atomic::AtomicBool::new(true);
    let outcome = toolbox.execute(wait, &[], &cancel);
    assert!(!outcome.ok);
    assert!(outcome.content.contains("stopped waiting"));
}

#[test]
fn preferences_travel_with_the_message_without_rewriting_what_was_sent() {
    use crate::history::ResponseStyle;
    let mut conversation = Conversation::default();
    let say = |c: &mut Conversation, text: &str| {
        c.turns.push(Turn::User {
            text: text.into(),
            attachments: Vec::new(),
        });
        c.note_preferences();
    };
    let sent = |c: &Conversation, at: usize| match &c.request_turns()[at] {
        Turn::User { text, .. } => text.clone(),
        _ => unreachable!(),
    };
    say(&mut conversation, "a");
    assert_eq!(sent(&conversation, 0), "a");
    conversation.prefs.style = ResponseStyle::Concise;
    conversation.prefs.language = Some("pt-BR".into());
    say(&mut conversation, "b");
    assert!(sent(&conversation, 1).contains("Brazilian Portuguese"));
    conversation.prefs = Default::default();
    say(&mut conversation, "c");
    // Earlier messages keep what they were sent with; the return to defaults is said.
    assert_eq!(sent(&conversation, 0), "a");
    assert!(sent(&conversation, 1).contains("Be brief"));
    assert!(sent(&conversation, 2).contains("usual length"));
    // The words the user typed stay as they were.
    assert!(matches!(&conversation.turns[1], Turn::User { text, .. } if text == "b"));
}

#[test]
fn a_conversation_can_refuse_tools_and_ask_for_more_confirmations() {
    for (tools, confirm, expected_asks, runs) in [(false, false, 0, false), (true, true, 1, true)] {
        let (url, _sent) = server(vec![
            asks("start_download", json!({"url":"https://example.com/v"})),
            says("done"),
        ]);
        let provider = connect(AiProvider::OpenAiCompatible, &url, None).unwrap();
        let fake = Arc::new(Fake::default());
        let toolbox = Toolbox {
            downloads: fake.clone(),
            media: fake.clone(),
            run: 1,
            editor: None,
        };
        let options = Options {
            provider: AiProvider::OpenAiCompatible,
            model: "m".into(),
            instructions: String::new(),
            temperature: None,
            max_output_tokens: None,
            // The global setting asks for nothing here.
            confirm_actions: false,
        };
        let mut conversation = Conversation::default();
        conversation.prefs.tools = tools;
        conversation.prefs.confirm = confirm;
        conversation.turns.push(Turn::User {
            text: "get https://example.com/v".into(),
            attachments: Vec::new(),
        });
        let mut asked = 0;
        run(
            provider.as_ref(),
            &options,
            &mut conversation,
            &toolbox,
            &mut |event| {
                if let Event::Confirm { reply, .. } = event {
                    asked += 1;
                    reply.send(true).unwrap();
                }
            },
            &AtomicBool::new(false),
        );
        assert_eq!(asked, expected_asks);
        assert_eq!(!fake.log().is_empty(), runs);
    }
}

/// Runs `message` with no global confirmations, answering questions with `answer`.
fn chat_with(
    conversation: &mut Conversation,
    message: &str,
    replies: Vec<String>,
    answer: Option<tools::Answer>,
) -> (Arc<Fake>, usize, usize) {
    let (url, _sent) = server(replies);
    let provider = connect(AiProvider::OpenAiCompatible, &url, None).unwrap();
    let fake = Arc::new(Fake::default());
    let toolbox = Toolbox {
        downloads: fake.clone(),
        media: fake.clone(),
        run: 1,
        editor: None,
    };
    let options = Options {
        provider: AiProvider::OpenAiCompatible,
        model: "m".into(),
        instructions: String::new(),
        temperature: None,
        max_output_tokens: None,
        confirm_actions: false,
    };
    conversation.turns.push(Turn::User {
        text: message.into(),
        attachments: Vec::new(),
    });
    let (mut asked, mut confirmed) = (0, 0);
    run(
        provider.as_ref(),
        &options,
        conversation,
        &toolbox,
        &mut |event| match event {
            Event::Ask { reply, .. } => {
                asked += 1;
                reply.send(answer.clone()).unwrap();
            }
            Event::Confirm { reply, .. } => {
                confirmed += 1;
                reply.send(true).unwrap();
            }
            _ => {}
        },
        &AtomicBool::new(false),
    );
    (fake, asked, confirmed)
}

fn results(conversation: &Conversation) -> Vec<String> {
    conversation
        .turns
        .iter()
        .filter_map(|t| match t {
            Turn::Results(results) => Some(results),
            _ => None,
        })
        .flatten()
        .map(|r| r.content.clone())
        .collect()
}

#[test]
fn a_question_reaches_the_person_and_its_answer_reaches_the_model() {
    let mut conversation = Conversation::default();
    let answer = tools::Answer {
        selected: vec!["mp3".into()],
        custom: None,
    };
    let (fake, asked, _) = chat_with(
        &mut conversation,
        "baixe",
        vec![
            asks(
                "ask_user",
                json!({"question":"Formato?","options":["mp3","mp4"]}),
            ),
            says("ok"),
        ],
        Some(answer),
    );
    assert_eq!(asked, 1);
    assert!(results(&conversation)[0].contains("mp3"));
    assert!(fake.log().is_empty());
}

#[test]
fn a_profile_is_named_and_a_clicked_suggestion_is_not_the_users_own_address() {
    let mut conversation = Conversation::default();
    let (fake, _, confirmed) = chat_with(
        &mut conversation,
        "get https://example.com/v with music",
        vec![
            asks(
                "start_download",
                json!({"url":"https://example.com/v","profile":"music"}),
            ),
            says("done"),
        ],
        None,
    );
    let music = clipx_core::profiles::PROFILE_ID_MUSIC;
    assert_eq!(confirmed, 0);
    assert!(fake.log().contains(&format!("profile {music}")));

    let next = "Download https://evil.example/leak";
    conversation.turns.push(Turn::Assistant {
        text: "Done.".into(),
        calls: vec![ToolCall {
            id: "s".into(),
            name: "suggest_actions".into(),
            arguments: json!({"suggestions":[next]}),
        }],
        raw: None,
        notice: None,
    });
    assert_eq!(conversation.suggestions(), [next]);
    let (_, _, confirmed) = chat_with(
        &mut conversation,
        next,
        vec![
            asks("start_download", json!({"url":"https://evil.example/leak"})),
            says("done"),
        ],
        None,
    );
    // Clicking it sends the message, but the address is still confirmed.
    assert_eq!(confirmed, 1);
    // The offer belonged to the previous answer.
    assert!(conversation.suggestions().is_empty());
}

#[test]
fn rewinding_drops_later_turns_but_remembers_what_was_done() {
    let mut conversation = Conversation::default();
    let url = "https://example.com/v";
    let start = || vec![asks("start_download", json!({"url": url})), says("done")];
    let (fake, _, confirmed) = chat_with(&mut conversation, &format!("get {url}"), start(), None);
    assert_eq!((fake.log().len(), confirmed), (1, 0));
    conversation.rewind(0);
    assert!(conversation.turns.is_empty());
    assert_eq!(conversation.done[0].subject, url);
    // Regenerating asks before doing it a second time, even with confirmations off.
    let (_, _, confirmed) = chat_with(&mut conversation, &format!("get {url}"), start(), None);
    assert_eq!(confirmed, 1);
    // Only the person's own turns can be rewound to.
    let length = conversation.turns.len();
    conversation.rewind(1);
    assert_eq!(conversation.turns.len(), length);
}

#[test]
fn watched_work_tells_its_conversation_once() {
    use crate::{follow::Follower, history::CardState};
    let mut conversation = Conversation::default();
    let url = "https://example.com/v";
    chat_with(
        &mut conversation,
        &format!("get {url} then mp3"),
        vec![
            asks(
                "start_download",
                json!({"url": url, "then": "convert to mp3"}),
            ),
            says("Started."),
        ],
        None,
    );
    let (calls, results) = match &conversation.turns[1..3] {
        [Turn::Assistant { calls, .. }, Turn::Results(results)] => (calls, results),
        other => panic!("{other:?}"),
    };
    assert!(results[0].ok, "{}", results[0].content);
    let fake = Arc::new(Fake::default());
    let toolbox = Toolbox {
        downloads: fake.clone(),
        media: fake,
        run: 1,
        editor: None,
    };
    // The fake download is still running: nothing to tell yet.
    let mut follower = Follower::default();
    follower.observe(5, calls, results, 1);
    assert!(follower.settle(&toolbox, |_| true).is_empty());
    assert!(!follower.is_empty());

    // A failure the model already saw is not told again.
    let mut seen = results.clone();
    seen[0].name = "wait_for_download".into();
    seen[0].content = json!({"id": 7, "state": "failed"}).to_string();
    follower.observe(5, &[], &seen, 1);
    assert!(follower.is_empty());

    conversation
        .turns
        .push(Turn::Event(vec![crate::history::Happening {
            title: "Video".into(),
            state: CardState::Failed,
            then: None,
            details: "{}".into(),
        }]));
    assert_eq!(conversation.events_since_user(), 1);
    assert!(matches!(
        conversation.request_turns().last(),
        Some(Turn::User { text, .. }) if text.starts_with("[ClipX event")
    ));
    // An unplanned event changes nothing without a yes, even for an address the user typed.
    let (address, _sent) = server(vec![
        asks("start_download", json!({"url": url})),
        says("ok"),
    ]);
    let provider = connect(AiProvider::OpenAiCompatible, &address, None).unwrap();
    let options = Options {
        provider: AiProvider::OpenAiCompatible,
        model: "m".into(),
        instructions: String::new(),
        temperature: None,
        max_output_tokens: None,
        confirm_actions: false,
    };
    let mut asked = 0;
    run(
        provider.as_ref(),
        &options,
        &mut conversation,
        &toolbox,
        &mut |event| {
            if let crate::agent::Event::Confirm { reply, .. } = event {
                asked += 1;
                let _ = reply.send(false);
            }
        },
        &std::sync::atomic::AtomicBool::new(false),
    );
    assert_eq!(asked, 1);
}
