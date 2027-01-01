//! Clippy, the assistant panel docked to the right of the main window.
//!
//! The engine lives in `clipx-ai`; `session` runs it on its own thread and the other
//! modules only draw what it reports.

mod cards;
mod composer;
mod desktop;
mod failure;
mod interact;
mod messages;
mod own;
mod past;
mod plan_card;
mod preferences;
mod session;
mod slash;

use crate::design::*;
use clipx_ai::follow::Follower;
use clipx_ai::history::CardState;
use clipx_ai::{
    agent,
    chat::{Notice, Target, Turn},
    history::{ContextUse, Conversation, Store},
    tools::{Confirm, Toolbox},
};
use clipx_core::profiles::{ProfileChange, ProfileEditor};
use clipx_core::{
    assistant::ClippySettings, downloads::Downloads, i18n, media_ops::MediaOperations,
};
use clipx_core::{
    downloads::{Delivery, DownloadEventKind},
    media_ops::OperationDelivery,
};
use gpui::{prelude::*, *};
use gpui_component::Sizable as _;
use gpui_component::{
    Disableable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    input::{InputEvent, InputState, TextareaState},
    scroll::ScrollableElement,
};
use std::{
    collections::HashMap,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::SyncSender,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// A product name, the same in every language.
pub(crate) const NAME: &str = "Clippy";

pub(crate) const DEFAULT_WIDTH: f32 = 360.;
const MIN_WIDTH: f32 = 300.;
const MAX_WIDTH: f32 = 560.;
/// What the panel always leaves to the page beside it.
const MAIN_MIN_WIDTH: f32 = 400.;

/// The width the panel gets for the width the user asked for.
pub(crate) fn panel_width(preferred: f32, viewport: f32, rail: f32) -> f32 {
    let room = (viewport - rail - MAIN_MIN_WIDTH).max(MIN_WIDTH);
    preferred.clamp(MIN_WIDTH, MAX_WIDTH).min(room)
}

/// Spacing and rounding shared by the header, messages, cards and composer.
const GUTTER: f32 = 14.;
const GAP: f32 = 8.;
const PAD: f32 = 12.;
const RADIUS: f32 = 10.;
/// Fully round ends, for every button of the panel.
const PILL: f32 = 999.;
/// The panel's icon-only buttons are circles of one size.
const BUTTON: f32 = crate::widgets::CONTROL_HEIGHT;
const BUTTON_ICON: f32 = 14.;

/// What the panel asks of the window.
pub(crate) enum Event {
    Close,
    PickModel(String),
    /// Show a library entry on the Downloads page.
    Locate(i64),
    OpenSettings,
    /// Move to a window of its own.
    PopOut,
    /// Return to the main window.
    Dock,
}

/// Asks the application to change profiles and waits for its answer.
struct Editor(async_channel::Sender<ProfileRequest>);

pub(crate) type ProfileRequest = (
    ProfileChange,
    std::sync::mpsc::SyncSender<Result<String, String>>,
);

impl ProfileEditor for Editor {
    fn change(&self, change: ProfileChange) -> Result<String, String> {
        let unavailable = || "ClipX could not change the profiles now".to_string();
        let (reply, answer) = std::sync::mpsc::sync_channel(1);
        self.0
            .try_send((change, reply))
            .map_err(|_| unavailable())?;
        answer
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| unavailable())?
    }
}

pub(crate) fn profile_editor() -> (
    Arc<dyn ProfileEditor>,
    async_channel::Receiver<ProfileRequest>,
) {
    let (sender, received) = async_channel::unbounded();
    (Arc::new(Editor(sender)), received)
}

/// What the settings say about who would answer.
pub(crate) struct Config {
    pub settings: ClippySettings,
    /// Models the provider listed.
    pub models: Vec<String>,
    /// Of the selected model, when its provider says.
    pub context_window: Option<u32>,
    pub configured: bool,
}

/// What the panel needs from the application to answer.
#[derive(Clone)]
pub(crate) struct Services {
    toolbox: Toolbox,
    runtime: tokio::runtime::Handle,
}

impl Services {
    pub(crate) fn new(
        downloads: Arc<dyn Downloads>,
        media: Arc<dyn MediaOperations>,
        runtime: tokio::runtime::Handle,
        editor: Arc<dyn ProfileEditor>,
    ) -> Self {
        Self {
            toolbox: Toolbox {
                downloads,
                media,
                editor: Some(editor),
                run: now_ms(),
            },
            runtime,
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// A call waiting for the user's permission.
struct Pending {
    call_id: String,
    prompt: Confirm,
    reply: SyncSender<bool>,
}

/// The reply being written.
struct Running {
    /// Tells its events apart from those of a reply that was left behind.
    number: u64,
    conversation: u64,
    /// The model answering, which the usage it reports belongs to.
    model: String,
    cancel: Arc<AtomicBool>,
    partial: String,
    /// The call now running.
    active: Option<String>,
    confirm: Option<Pending>,
    asking: Option<interact::Asking>,
    /// Picks the phrases shown while waiting.
    seed: u64,
    /// Stopped, but a tool already started still has to report.
    stopping: bool,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Chat,
    History,
    Settings,
}

impl View {
    fn key(self) -> &'static str {
        match self {
            Self::Chat => "assistant-chat",
            Self::History => "assistant-history",
            Self::Settings => "assistant-settings",
        }
    }
}

pub(crate) struct AssistantPanel {
    services: Services,
    /// Oldest first. The last one may be empty and not yet saved.
    conversations: Vec<Conversation>,
    current: usize,
    /// At most one reply for each conversation; they carry on out of sight.
    running: Vec<Running>,
    /// Work started by replies, to be told about when it ends.
    follower: Follower,
    /// A look at that work is already due.
    settling: bool,
    replies: u64,
    history: async_channel::Sender<session::Write>,
    view: View,
    input: Entity<TextareaState>,
    /// The message being rewritten, by its position, and the field it is in.
    editing: Option<usize>,
    edit_input: Entity<TextareaState>,
    hint: Hint,
    /// The history's search field.
    search: Entity<InputState>,
    /// An answer to a question in the user's own words.
    answer_input: Entity<InputState>,
    config: Config,
    /// Full paths picked for the next message.
    attachments: Vec<String>,
    /// The command selected in the slash menu, and whether Escape closed it.
    slash: usize,
    slash_closed: bool,
    /// The conversation whose new title is being typed out in the header.
    typing: Option<u64>,
    /// The conversation being renamed in the history, and the field.
    renaming: Option<u64>,
    rename_input: Entity<InputState>,
    /// What the cards of this conversation show, read from the services.
    tracked: HashMap<Target, cards::Tracked>,
    /// The cards are being read.
    refreshing: bool,
    scroll: ScrollHandle,
    focus: FocusHandle,
    /// The window the text fields belong to, and what listens to them there.
    window: WindowId,
    bound: Vec<Subscription>,
    hints: Task<()>,
    /// Shown in a window of its own.
    popped: bool,
    desktop: desktop::Desktop,
}

/// What exists per window: the text fields and what follows them.
struct Fields {
    input: Entity<TextareaState>,
    edit_input: Entity<TextareaState>,
    rename_input: Entity<InputState>,
    search: Entity<InputState>,
    answer_input: Entity<InputState>,
    bound: Vec<Subscription>,
    hints: Task<()>,
}

impl EventEmitter<Event> for AssistantPanel {}

impl AssistantPanel {
    pub(crate) fn new(
        services: Services,
        config: Config,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Fields {
            input,
            edit_input,
            rename_input,
            search,
            answer_input,
            bound,
            hints,
        } = Self::fields(w, cx);
        let store = Store::new(&clipx_platform::directories().0);
        let history = session::history_writer(store.clone());
        cx.spawn(async move |this, cx| {
            let past = cx
                .background_executor()
                .spawn(async move { store.load() })
                .await;
            let _ = this.update(cx, |s, cx| {
                let mut past = past;
                // One written while the files were being read is already here.
                past.retain(|p| s.index_of(p.id).is_none());
                s.current += past.len();
                s.conversations.splice(0..0, past);
                cx.notify();
            });
        })
        .detach();
        // The engines say when something changes; progress alone is never news.
        let mut downloads = services.toolbox.downloads.subscribe();
        cx.spawn(async move |this, cx| {
            while let Some(delivery) = downloads.next().await {
                if matches!(&delivery, Delivery::Event(e) if e.kind == DownloadEventKind::Progress)
                {
                    continue;
                }
                if this.update(cx, |s, cx| s.schedule_settle(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        let mut operations = services.toolbox.media.subscribe();
        cx.spawn(async move |this, cx| {
            while let Some(delivery) = operations.next().await {
                if matches!(&delivery, OperationDelivery::Event(e)
                    if e.kind == DownloadEventKind::Progress)
                {
                    continue;
                }
                if this.update(cx, |s, cx| s.schedule_settle(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // Progress comes from the services, which have their own pace.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                if this.update(cx, |s, cx| s.refresh_cards(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        Self {
            services,
            conversations: vec![Conversation::default()],
            current: 0,
            running: Vec::new(),
            follower: Follower::default(),
            settling: false,
            replies: 0,
            history,
            view: View::Chat,
            input,
            editing: None,
            edit_input,
            hint: Hint::default(),
            search,
            answer_input,
            config,
            attachments: Vec::new(),
            slash: 0,
            slash_closed: false,
            typing: None,
            renaming: None,
            rename_input,
            tracked: HashMap::new(),
            refreshing: false,
            scroll: ScrollHandle::new(),
            focus: cx.focus_handle(),
            window: w.window_handle().window_id(),
            bound,
            hints,
            popped: false,
            desktop: Default::default(),
        }
    }

    fn fields(w: &mut Window, cx: &mut Context<Self>) -> Fields {
        let mut bound = Vec::new();
        let input = cx.new(|cx| {
            TextareaState::new(w, cx)
                .auto_grow(1, 6)
                .submit_on_enter(true)
                .placeholder(i18n::t("assistant-placeholder"))
        });
        bound.push(
            cx.subscribe_in(&input, w, |s, _, event: &InputEvent, w, cx| match event {
                InputEvent::PressEnter { shift: false, .. } => s.submit(w, cx),
                InputEvent::Change | InputEvent::Focus => {
                    if matches!(event, InputEvent::Change) {
                        s.slash = 0;
                        s.slash_closed = false;
                    }
                    s.rest_hint(w, cx);
                    cx.notify();
                }
                InputEvent::Blur => cx.notify(),
                _ => {}
            }),
        );
        let edit_input = cx.new(|cx| {
            TextareaState::new(w, cx)
                .auto_grow(1, 8)
                .submit_on_enter(true)
        });
        bound.push(cx.subscribe_in(
            &edit_input,
            w,
            |s, _, event: &InputEvent, w, cx| match event {
                InputEvent::PressEnter { shift: false, .. } => s.confirm_edit(w, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        ));
        // The hint under the empty field changes now and then.
        let hints = cx.spawn_in(w, async move |this, cx| {
            loop {
                cx.background_executor().timer(HINT_EVERY).await;
                if this.update_in(cx, |s, w, cx| s.turn_hint(w, cx)).is_err() {
                    break;
                }
            }
        });
        let rename_input = cx.new(|cx| InputState::new(w, cx));
        bound.push(cx.subscribe(&rename_input, |s, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                s.finish_rename(cx);
            }
        }));
        let search =
            cx.new(|cx| InputState::new(w, cx).placeholder(i18n::t("assistant-history-search")));
        bound.push(cx.subscribe(&search, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        }));
        let answer_input =
            cx.new(|cx| InputState::new(w, cx).placeholder(i18n::t("assistant-question-own")));
        bound.push(
            cx.subscribe_in(&answer_input, w, |s, input, event: &InputEvent, w, cx| {
                match event {
                    InputEvent::PressEnter { .. } => s.confirm_answer(w, cx),
                    InputEvent::Change => {
                        // Writing replaces a single choice.
                        if !input.read(cx).value().trim().is_empty()
                            && let Some(asking) = s.replying_mut().and_then(|r| r.asking.as_mut())
                            && !asking.question.multiple
                        {
                            asking.picked.clear();
                        }
                        cx.notify();
                    }
                    _ => {}
                }
            }),
        );
        Fields {
            input,
            edit_input,
            rename_input,
            search,
            answer_input,
            bound,
            hints,
        }
    }

    /// Makes the panel ready to be shown in `w`, keeping everything written in it.
    pub(crate) fn bind(&mut self, popped: bool, w: &mut Window, cx: &mut Context<Self>) {
        if popped && !self.popped {
            self.enter_desktop(cx);
        }
        self.popped = popped;
        cx.notify();
        if self.window == w.window_handle().window_id() {
            return;
        }
        self.window = w.window_handle().window_id();
        let draft = self.input.read(cx).value().to_string();
        let edit = self.edit_input.read(cx).value().to_string();
        let search = self.search.read(cx).value().to_string();
        let answer = self.answer_input.read(cx).value().to_string();
        let fields = Self::fields(w, cx);
        self.input = fields.input;
        self.edit_input = fields.edit_input;
        self.rename_input = fields.rename_input;
        self.search = fields.search;
        self.answer_input = fields.answer_input;
        self.bound = fields.bound;
        self.hints = fields.hints;
        self.renaming = None;
        self.hint = Hint::default();
        // Inserting, unlike setting, leaves the cursor at the end.
        self.input
            .update(cx, |input, cx| input.insert(draft, w, cx));
        self.edit_input
            .update(cx, |input, cx| input.insert(edit, w, cx));
        self.search
            .update(cx, |input, cx| input.set_value(search, w, cx));
        self.answer_input
            .update(cx, |input, cx| input.set_value(answer, w, cx));
        self.sync_placeholder(w, cx);
        self.scroll.scroll_to_bottom();
    }

    pub(crate) fn configure(&mut self, config: Config, cx: &mut Context<Self>) {
        self.config = config;
        if !self.config.settings.enabled {
            self.follower = Follower::default();
            let replying: Vec<_> = self.running.iter().map(|r| r.conversation).collect();
            for conversation in replying {
                self.stop_reply(conversation, cx);
            }
        }
        cx.notify();
    }

    /// Settings chosen while there is no main window to pass them on.
    pub(crate) fn use_settings(&mut self, settings: ClippySettings, cx: &mut Context<Self>) {
        self.config.settings = settings;
        cx.notify();
    }

    pub(crate) fn focus_composer(&self, w: &mut Window, cx: &mut Context<Self>) {
        let handle = self.input.focus_handle(cx);
        w.focus(&handle, cx);
    }

    /// Whether the keyboard is somewhere inside the panel.
    pub(crate) fn has_focus(&self, w: &Window, cx: &App) -> bool {
        self.focus.contains_focused(w, cx)
    }

    pub(crate) fn sync_placeholder(&self, w: &mut Window, cx: &mut Context<Self>) {
        let key = self.hint.key();
        self.input
            .update(cx, |input, cx| input.set_placeholder(i18n::t(key), w, cx));
        self.search.update(cx, |search, cx| {
            search.set_placeholder(i18n::t("assistant-history-search"), w, cx)
        });
        self.answer_input.update(cx, |answer, cx| {
            answer.set_placeholder(i18n::t("assistant-question-own"), w, cx)
        });
    }

    /// Whether the hint may change: nobody is in the field or has written in it.
    fn hint_free(&self, w: &Window, cx: &App) -> bool {
        self.view == View::Chat
            && self.input.read(cx).value().is_empty()
            && !self.input.focus_handle(cx).is_focused(w)
    }

    /// Back to the plain invitation.
    fn rest_hint(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.hint.shown != 0 || self.hint.fading {
            self.hint.shown = 0;
            self.hint.fading = false;
            self.sync_placeholder(w, cx);
        }
    }

    fn turn_hint(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.hint_free(w, cx) {
            self.rest_hint(w, cx);
            return;
        }
        if cx.reduce_motion() {
            self.next_hint(w, cx);
            return;
        }
        // Fade out, swap the words, fade in.
        self.hint.fading = true;
        cx.notify();
        cx.spawn_in(w, async move |this, cx| {
            cx.background_executor().timer(HINT_FADE).await;
            let _ = this.update_in(cx, |s, w, cx| {
                if s.hint.fading && s.hint_free(w, cx) {
                    s.next_hint(w, cx);
                }
            });
        })
        .detach();
    }

    fn next_hint(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.hint.advance();
        self.sync_placeholder(w, cx);
        cx.notify();
    }

    fn show(&mut self, view: View, w: &mut Window, cx: &mut Context<Self>) {
        self.view = if self.view == view { View::Chat } else { view };
        // The message field only exists in the chat; the keyboard stays in the panel.
        if self.view == View::Chat {
            self.scroll.scroll_to_bottom();
            self.focus_composer(w, cx);
        } else {
            self.scroll.set_offset(point(px(0.), px(0.)));
            w.focus(&self.focus, cx);
        }
        cx.notify();
    }

    fn at_bottom(&self) -> bool {
        -self.scroll.offset().y >= self.scroll.max_offset().y - px(48.)
    }

    /// Keeps the newest words in view, unless the user scrolled up to read.
    fn follow(&self, was_at_bottom: bool) {
        if was_at_bottom {
            self.scroll.scroll_to_bottom();
        }
    }

    /// Reads the services and the disk in the background and keeps what the cards show.
    fn refresh_cards(&mut self, cx: &mut Context<Self>) {
        if self.refreshing {
            return;
        }
        let conversation = &self.conversations[self.current];
        let id = conversation.id;
        let wanted: Vec<_> = conversation
            .turns
            .iter()
            .filter_map(|turn| match turn {
                Turn::Results(results) => Some(results),
                _ => None,
            })
            .flatten()
            .filter_map(|result| {
                let target = result.target.clone()?;
                let stored = conversation.cards.get(&target.key()).cloned();
                Some((target, stored, result.content.clone()))
            })
            .collect();
        if wanted.is_empty() {
            return;
        }
        self.refreshing = true;
        let toolbox = self.services.toolbox.clone();
        cx.spawn(async move |this, cx| {
            let tracked = cx
                .background_executor()
                .spawn(async move {
                    wanted
                        .into_iter()
                        .map(|(target, stored, result)| {
                            let tracked = cards::track(&toolbox, &target, stored, &result);
                            (target, tracked)
                        })
                        .collect::<HashMap<_, _>>()
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.refreshing = false;
                s.keep_cards(id, tracked, cx);
            });
        })
        .detach();
    }

    fn keep_cards(
        &mut self,
        conversation: u64,
        tracked: HashMap<Target, cards::Tracked>,
        cx: &mut Context<Self>,
    ) {
        // Another conversation may have been opened meanwhile.
        let Some(index) = self.index_of(conversation).filter(|&i| i == self.current) else {
            return;
        };
        let mut changed = false;
        for (target, entry) in &tracked {
            let key = target.key();
            let kept = self.conversations[index].cards.get(&key);
            if !entry.live || kept == Some(&entry.card) {
                continue;
            }
            // Tried again in place, as from the library: the failure is not forgotten.
            let over = |state| matches!(state, CardState::Failed | CardState::Cancelled);
            if let Some(error) = kept
                .filter(|c| over(c.state) && !over(entry.card.state))
                .map(|c| c.error.clone())
            {
                self.conversations[index].record_failure(&key, error);
            }
            self.conversations[index]
                .cards
                .insert(key, entry.card.clone());
            changed = true;
        }
        if changed {
            self.save(index);
        }
        if tracked != self.tracked {
            let was_at_bottom = self.at_bottom();
            self.tracked = tracked;
            self.follow(was_at_bottom);
            cx.notify();
        }
    }

    fn toggle_call(&mut self, mark: &str, cx: &mut Context<Self>) {
        let open = &mut self.conversations[self.current].open;
        if !open.remove(mark) {
            open.insert(mark.to_string());
        }
        self.save(self.current);
        cx.notify();
    }

    /// Only out of sight: the turn, its details and any work under way are untouched.
    fn dismiss_notice(&mut self, mark: &str, cx: &mut Context<Self>) {
        self.conversations[self.current]
            .hidden
            .insert(mark.to_string());
        self.save(self.current);
        cx.notify();
    }

    fn toggle_plan(&mut self, mark: &str, cx: &mut Context<Self>) {
        let folded = &mut self.conversations[self.current].folded;
        if !folded.remove(mark) {
            folded.insert(mark.to_string());
        }
        self.save(self.current);
        cx.notify();
    }

    /// Asks once for a name, after the first exchange worth one.
    fn name_conversation(&mut self, id: u64, cx: &mut Context<Self>) {
        if !self.config.configured || !self.config.settings.enabled {
            return;
        }
        let Some(index) = self.index_of(id) else {
            return;
        };
        let Some(message) = clipx_ai::title::subject(&self.conversations[index]) else {
            return;
        };
        self.conversations[index].titled = true;
        self.save(index);
        let named = session::title(self.services.clone(), self.config.settings.clone(), message);
        cx.spawn(async move |this, cx| {
            let Ok(name) = named.recv().await else {
                return;
            };
            let length = name.chars().count() as u64;
            let typed = this.update(cx, |s, cx| {
                let Some(index) = s.index_of(id) else {
                    return false;
                };
                // Renamed by hand meanwhile.
                if s.conversations[index].name.is_some() {
                    return false;
                }
                s.conversations[index].name = Some(name);
                s.save(index);
                if index == s.current {
                    s.typing = Some(id);
                }
                cx.notify();
                true
            });
            if typed.is_ok_and(|typed| typed) {
                cx.background_executor()
                    .timer(TYPED_CHAR * length as u32)
                    .await;
                let _ = this.update(cx, |s, cx| {
                    s.typing = None;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// "Clippy" until the conversation has a name of its own.
    fn heading(&self, cx: &App) -> AnyElement {
        let conversation = &self.conversations[self.current];
        let frame = div()
            .id("assistant-title")
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(rem_px(14.))
            .font_weight(FontWeight::BOLD);
        let Some(name) = conversation.name.clone() else {
            return frame.child(NAME).into_any_element();
        };
        let frame = frame.tooltip(crate::widgets::tooltip(name.clone()));
        if self.typing != Some(conversation.id) || cx.reduce_motion() {
            return frame.child(name).into_any_element();
        }
        let length = name.chars().count();
        frame
            .with_animation(
                ("assistant-title-typing", conversation.id as usize),
                Animation::new(TYPED_CHAR * length as u32),
                move |d, t| {
                    let shown = (t * length as f32).ceil() as usize;
                    d.child(name.chars().take(shown).collect::<String>())
                },
            )
            .into_any_element()
    }

    fn answer(&mut self, allow: bool, cx: &mut Context<Self>) {
        if let Some(pending) = self.replying_mut().and_then(|r| r.confirm.take()) {
            let _ = pending.reply.send(allow);
            cx.notify();
        }
    }

    fn save(&self, index: usize) {
        if let Some(conversation) = self.conversations.get(index)
            && !conversation.prefs.temporary
            && !conversation.turns.is_empty()
        {
            let _ = self
                .history
                .try_send(session::Write::Save(Box::new(conversation.clone())));
        }
    }

    fn index_of(&self, id: u64) -> Option<usize> {
        self.conversations.iter().position(|c| c.id == id)
    }

    fn reply_of(&self, conversation: u64) -> Option<&Running> {
        self.running.iter().find(|r| r.conversation == conversation)
    }

    /// The reply of the conversation on screen.
    fn replying(&self) -> Option<&Running> {
        self.reply_of(self.conversations[self.current].id)
    }

    fn replying_mut(&mut self) -> Option<&mut Running> {
        let shown = self.conversations[self.current].id;
        self.running.iter_mut().find(|r| r.conversation == shown)
    }

    /// The user's Stop: the reply on screen ends and nothing carries on by itself.
    fn stop(&mut self, cx: &mut Context<Self>) {
        let shown = self.conversations[self.current].id;
        self.follower.stopped(shown);
        self.stop_reply(shown, cx);
    }

    /// Stops a reply. Words already received stay.
    fn stop_reply(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(at) = self.running.iter().position(|r| r.conversation == id) else {
            return;
        };
        let running = &mut self.running[at];
        running.cancel.store(true, Ordering::Relaxed);
        // Declining lets the thread record the calls and finish.
        if running.confirm.take().is_some() || running.asking.take().is_some() {
            running.stopping = true;
            cx.notify();
            return;
        }
        let partial = running.partial.clone();
        let Some(index) = self.index_of(id) else {
            self.running.remove(at);
            return;
        };
        if matches!(
            self.conversations[index].turns.last(),
            Some(Turn::Assistant { calls, .. }) if !calls.is_empty()
        ) {
            // A tool is running; its result belongs in the history.
            self.running[at].stopping = true;
        } else {
            // A blocked request may take a while to notice, so it is left behind.
            self.conversations[index].turns.push(Turn::Assistant {
                text: partial,
                calls: Vec::new(),
                raw: None,
                notice: Some(Notice::Stopped),
            });
            self.running.remove(at);
            self.save(index);
        }
        cx.notify();
    }

    fn schedule_settle(&mut self, cx: &mut Context<Self>) {
        if self.settling || self.follower.is_empty() {
            return;
        }
        self.settling = true;
        // Things that end together are told together.
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE_DELAY).await;
            let _ = this.update(cx, |s, cx| {
                s.settling = false;
                s.settle(cx);
            });
        })
        .detach();
    }

    /// Tells each conversation how the work it started ended.
    fn settle(&mut self, cx: &mut Context<Self>) {
        let (conversations, running) = (&self.conversations, &self.running);
        // A reply under way may be waiting for the very same work.
        let ready = |id| {
            running.iter().all(|r| r.conversation != id)
                && conversations.iter().any(|c| {
                    c.id == id
                        && matches!(
                            c.turns.last(),
                            Some(Turn::Assistant { .. } | Turn::Event(_))
                        )
                })
        };
        let told = self.follower.settle(&self.services.toolbox, ready);
        for (id, happenings) in told {
            let Some(index) = self.index_of(id) else {
                continue;
            };
            let was_at_bottom = self.at_bottom();
            self.conversations[index]
                .turns
                .push(Turn::Event(happenings));
            self.save(index);
            if self.config.configured
                && self.config.settings.enabled
                && self.conversations[index].events_since_user() <= MAX_AUTOMATIC
            {
                self.generate(index, cx);
            }
            if index == self.current {
                self.refresh_cards(cx);
                self.follow(was_at_bottom);
            }
            cx.notify();
        }
    }

    fn leave_conversation(&mut self, cx: &mut Context<Self>) {
        // A temporary conversation is gone once it is left.
        if let Some(left) = self.conversations.get(self.current)
            && left.prefs.temporary
            && !left.turns.is_empty()
        {
            let id = left.id;
            self.running.retain(|r| r.conversation != id);
            self.follower.forget(id);
            self.conversations.remove(self.current);
            self.current = 0;
            if self.conversations.is_empty() {
                self.conversations.push(Conversation::default());
            }
        }
        self.attachments.clear();
        self.tracked.clear();
        self.editing = None;
        self.typing = None;
        self.renaming = None;
        self.view = View::Chat;
        cx.notify();
    }

    /// Moves to an empty conversation, reusing one instead of piling them up.
    fn start_new(&mut self) {
        match self.conversations.iter().position(|c| c.turns.is_empty()) {
            Some(empty) => {
                self.current = empty;
                // A new conversation starts from the defaults.
                self.conversations[empty] = Conversation::default();
            }
            None => {
                self.conversations.push(Conversation::default());
                self.current = self.conversations.len() - 1;
            }
        }
    }

    fn new_conversation(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.leave_conversation(cx);
        self.clear_answer(w, cx);
        self.start_new();
        self.focus_composer(w, cx);
        cx.notify();
    }

    fn open_conversation(&mut self, id: u64, cx: &mut Context<Self>) {
        // Picking the open one again must not drop what is attached to it.
        if self.index_of(id) == Some(self.current) {
            self.view = View::Chat;
            cx.notify();
            return;
        }
        self.leave_conversation(cx);
        if let Some(index) = self.index_of(id) {
            self.current = index;
        }
        self.refresh_cards(cx);
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    fn delete_conversation(&mut self, id: u64, cx: &mut Context<Self>) {
        self.running.retain(|r| r.conversation != id);
        self.follower.forget(id);
        let Some(index) = self.index_of(id) else {
            return;
        };
        let shown = self.conversations[self.current].id;
        self.conversations.remove(index);
        let _ = self.history.try_send(session::Write::Delete(id));
        match self.index_of(shown) {
            Some(index) if shown != id => self.current = index,
            _ => self.start_new(),
        }
        cx.notify();
    }

    fn attach(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let prompt = crate::prompt_for_media_files_native(
            w,
            true,
            Some(i18n::t("assistant-attach").into()),
            cx,
        );
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = prompt.recv().await else {
                return;
            };
            let _ = this.update(cx, |s, cx| {
                let (media, _) = clipx_media::partition_media_inputs(paths);
                for path in media {
                    // A path that is not text cannot be named to a model.
                    if let Some(path) = path.to_str()
                        && s.attachments.len() < composer::MAX_ATTACHMENTS
                        && !s.attachments.iter().any(|a| a == path)
                    {
                        s.attachments.push(path.to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn submit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let text = self.input.read(cx).value().trim().to_string();
        if (text.is_empty() && self.attachments.is_empty())
            || self.replying().is_some()
            || !self.config.configured
        {
            return;
        }
        self.input
            .update(cx, |input, cx| input.set_value("", w, cx));
        self.ask(text, cx);
    }

    fn ask(&mut self, text: String, cx: &mut Context<Self>) {
        if self.replying().is_some() || !self.config.configured {
            return;
        }
        let conversation = &mut self.conversations[self.current];
        if conversation.id == 0 {
            conversation.id = now_ms();
        }
        conversation.turns.push(Turn::User {
            text,
            attachments: std::mem::take(&mut self.attachments),
        });
        conversation.note_preferences();
        let first = conversation.turns.len() == 1;
        self.save(self.current);
        self.generate(self.current, cx);
        if first {
            self.settle_composer(cx);
        }
    }

    /// Asks again after a reply that failed or was stopped.
    fn retry(&mut self, cx: &mut Context<Self>) {
        if self.replying().is_some() || !self.config.configured {
            return;
        }
        let turns = &mut self.conversations[self.current].turns;
        if matches!(
            turns.last(),
            Some(Turn::Assistant { calls, raw: None, notice: Some(_), .. }) if calls.is_empty()
        ) {
            turns.pop();
            let at = turns.len();
            let mark = format!("{at}:error");
            let conversation = &mut self.conversations[self.current];
            conversation.failures.remove(&at);
            // Another failure in the same place must be seen.
            conversation.hidden.remove(&mark);
            conversation.open.remove(&mark);
            self.conversations[self.current].note_preferences();
            self.generate(self.current, cx);
        }
    }

    fn generate(&mut self, index: usize, cx: &mut Context<Self>) {
        let conversation = self.conversations[index].clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.replies += 1;
        let number = self.replies;
        self.running.push(Running {
            number,
            conversation: conversation.id,
            model: self.config.settings.model(),
            cancel: cancel.clone(),
            partial: String::new(),
            active: None,
            confirm: None,
            asking: None,
            seed: now_ms(),
            stopping: false,
        });
        let shown = index == self.current;
        let events = session::reply(
            self.services.clone(),
            self.config.settings.clone(),
            conversation,
            cancel,
        );
        cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                if this.update(cx, |s, cx| s.apply(number, event, cx)).is_err() {
                    return;
                }
            }
            let _ = this.update(cx, |s, cx| {
                let ended = s
                    .running
                    .iter()
                    .find(|r| r.number == number)
                    .map(|r| r.conversation);
                s.running.retain(|r| r.number != number);
                if let Some(ended) = ended {
                    s.name_conversation(ended, cx);
                }
                // News held back while this reply ran can be told now.
                s.schedule_settle(cx);
                cx.notify();
            });
        })
        .detach();
        if shown {
            self.scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    fn apply(&mut self, number: u64, event: agent::Event, cx: &mut Context<Self>) {
        let was_at_bottom = self.at_bottom();
        let shown = self.conversations[self.current].id;
        let Some(running) = self.running.iter_mut().find(|r| r.number == number) else {
            return;
        };
        let visible = running.conversation == shown;
        match event {
            agent::Event::Text(text) => running.partial.push_str(&text),
            agent::Event::Usage(tokens) => {
                let (id, model) = (running.conversation, running.model.clone());
                if let Some(index) = self.index_of(id) {
                    self.conversations[index].context = Some(ContextUse { model, tokens });
                }
            }
            agent::Event::Failure(detail) => {
                let id = running.conversation;
                if let Some(index) = self.index_of(id) {
                    // It belongs to the turn that reports the failure, which comes next.
                    let conversation = &mut self.conversations[index];
                    let at = conversation.turns.len();
                    conversation.failures.insert(at, detail);
                }
            }
            agent::Event::Running(call) => running.active = Some(call),
            agent::Event::Confirm {
                call_id,
                prompt,
                reply,
            } => {
                // A reply already stopped asks nothing.
                if !running.stopping {
                    running.confirm = Some(Pending {
                        call_id,
                        prompt,
                        reply,
                    });
                }
            }
            agent::Event::Ask {
                call_id,
                question,
                reply,
            } => {
                if !running.stopping {
                    running.asking = Some(interact::Asking {
                        call_id,
                        question,
                        reply,
                        picked: Vec::new(),
                    });
                }
            }
            agent::Event::Turn(turn) => {
                running.partial.clear();
                running.active = None;
                // A copy, so the borrow of `running` ends here.
                let id = running.conversation;
                if let Some(index) = self.index_of(id) {
                    if let Turn::Results(results) = &turn
                        && let Some(Turn::Assistant { calls, .. }) =
                            self.conversations[index].turns.last()
                    {
                        let run = self.services.toolbox.run;
                        self.follower.observe(id, calls, results, run);
                        let calls = calls.clone();
                        let toolbox = &self.services.toolbox;
                        self.conversations[index]
                            .note_attempts(&calls, results, |target| toolbox.outcome(target));
                    }
                    self.conversations[index].turns.push(turn);
                    self.save(index);
                    self.refresh_cards(cx);
                    self.schedule_settle(cx);
                }
            }
        }
        if visible {
            self.follow(was_at_bottom);
        }
        cx.notify();
    }

    fn header(&self, p: Palette, cx: &Context<Self>) -> Div {
        let button = |id: &'static str, glyph: &str, tip: &str, on: bool| {
            round_button(id, glyph, i18n::t(tip), on, p, cx)
        };
        row()
            .w_full()
            .flex_shrink_0()
            .h(rem_px(46.))
            .pl(px(GUTTER))
            .pr(px(GAP))
            .gap(px(2.))
            .border_b_1()
            .border_color(p.line)
            .child(self.heading(cx))
            .child(
                button("assistant-new", "square-pen", "assistant-new", false)
                    .on_click(cx.listener(|s, _, w, cx| s.new_conversation(w, cx))),
            )
            .child(
                button(
                    "assistant-history-toggle",
                    "clock",
                    "assistant-history",
                    self.view == View::History,
                )
                .on_click(cx.listener(|s, _, w, cx| s.show(View::History, w, cx))),
            )
            .child(
                button(
                    "assistant-settings-toggle",
                    "settings-2",
                    "assistant-settings",
                    self.view == View::Settings,
                )
                .on_click(cx.listener(|s, _, w, cx| s.show(View::Settings, w, cx))),
            )
            .child(
                button(
                    "assistant-pop-out",
                    "external-link",
                    "assistant-pop-out",
                    false,
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::PopOut))),
            )
            .child(
                button("assistant-close", "x", "assistant-close", false)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::Close))),
            )
    }

    fn welcome(&self, p: Palette, cx: &Context<Self>) -> Div {
        let suggestions = SUGGESTIONS.iter().enumerate().map(|(i, (glyph, key))| {
            let prompt = i18n::t(key);
            list_row(("assistant-suggestion", i), glyph, prompt.clone(), p)
                .on_click(cx.listener(move |v, _, _, cx| v.ask(prompt.clone(), cx)))
        });
        col()
            .w_full()
            // Fills the height above the composer and still scrolls when it does not fit.
            .flex_grow(1.)
            .flex_shrink_0()
            .justify_center()
            .gap(px(GAP))
            .py(px(20.))
            .child(
                div()
                    .size(px(40.))
                    .mb(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(11.))
                    .bg(p.accent.opacity(0.12))
                    .child(icon("clippy").size(px(22.)).text_color(p.accent)),
            )
            .child(
                div()
                    .text_size(rem_px(19.))
                    .font_weight(FontWeight::BOLD)
                    .whitespace_normal()
                    .child(i18n::t("assistant-greeting")),
            )
            .child(
                div()
                    .mb(px(12.))
                    .text_color(p.dim)
                    .whitespace_normal()
                    .child(i18n::t("assistant-intro")),
            )
            .children(suggestions)
    }

    fn unconfigured(&self, p: Palette, cx: &Context<Self>) -> Div {
        col()
            .w_full()
            .flex_grow(1.)
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .gap(px(GAP))
            .py(px(20.))
            .text_center()
            .child(
                div()
                    .size(px(44.))
                    .mb(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(PAD))
                    .bg(p.accent.opacity(0.12))
                    .child(icon("clippy").size(px(24.)).text_color(p.accent)),
            )
            .child(
                div()
                    .w_full()
                    .text_size(rem_px(16.))
                    .font_weight(FontWeight::BOLD)
                    .whitespace_normal()
                    .child(i18n::t("assistant-setup-title")),
            )
            .child(
                div()
                    .w_full()
                    .mb(px(8.))
                    .text_color(p.dim)
                    .whitespace_normal()
                    .child(i18n::t("assistant-setup-body")),
            )
            .child(open_settings_button("assistant-setup", true, p, cx))
    }

    fn chat(&self, p: Palette, cx: &Context<Self>) -> Div {
        if !self.conversations[self.current].turns.is_empty() {
            self.transcript(p, cx)
        } else if !self.config.configured {
            self.unconfigured(p, cx)
        } else {
            self.welcome(p, cx)
        }
    }
}

/// How long after a change the watched work is looked at.
const SETTLE_DELAY: Duration = Duration::from_millis(1200);
/// Events that may draw a reply before the user writes again, so nothing runs away.
const MAX_AUTOMATIC: usize = 6;

/// How often the hint in the empty message field changes, and how long it takes to leave.
const HINT_EVERY: Duration = Duration::from_secs(9);
const HINT_FADE: Duration = Duration::from_millis(220);
/// The pace a new title is typed at.
const TYPED_CHAR: Duration = Duration::from_millis(35);

/// What the empty field can suggest; the plain invitation returns between them.
const HINTS: [&str; 5] = [
    "assistant-hint-download",
    "assistant-hint-convert",
    "assistant-hint-profile",
    "assistant-hint-trim",
    "assistant-hint-recent",
];

#[derive(Default)]
struct Hint {
    /// Turns taken; even shows the invitation, odd one of [`HINTS`].
    shown: usize,
    fading: bool,
}

impl Hint {
    fn key(&self) -> &'static str {
        if self.shown.is_multiple_of(2) {
            "assistant-placeholder"
        } else {
            HINTS[self.shown / 2 % HINTS.len()]
        }
    }

    fn advance(&mut self) {
        self.shown = (self.shown + 1) % (2 * HINTS.len());
        self.fading = false;
    }
}

/// Starting points offered on an empty conversation.
const SUGGESTIONS: [(&str, &str); 4] = [
    ("download", "assistant-suggest-download"),
    ("repeat", "assistant-suggest-convert"),
    ("clock", "assistant-suggest-recent"),
    ("folder", "assistant-suggest-organize"),
];

/// The scrolling middle of the panel. Its content must not shrink.
fn scroll_area(scroll: &ScrollHandle) -> Stateful<Div> {
    div()
        .id("assistant-scroll")
        .size_full()
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .track_scroll(scroll)
}

/// An icon-only button: a circle with the same states everywhere in the panel.
/// A button sizes its icon from its own size step, three quarters of it, whatever the
/// icon asked for; left alone that follows the font size and sits off centre.
fn glyph_size(glyph: f32) -> gpui_component::Size {
    gpui_component::Size::Size(px(glyph / 0.75))
}

fn round_button(
    id: impl Into<ElementId>,
    glyph: &str,
    label: String,
    selected: bool,
    p: Palette,
    cx: &App,
) -> Button {
    let variant = ButtonCustomVariant::new(cx);
    let variant = if selected {
        variant
            .color(p.accent.opacity(0.14))
            .foreground(p.accent)
            .hover(p.accent.opacity(0.22))
            .active(p.accent.opacity(0.28))
    } else {
        variant
            .foreground(p.text_secondary)
            .hover_foreground(p.text)
            .hover(p.action_hover)
            .active(p.action_active)
    };
    Button::new(id)
        .custom(variant)
        .size(px(BUTTON))
        .with_size(glyph_size(BUTTON_ICON))
        .p_0()
        .flex_shrink_0()
        .rounded(px(PILL))
        .icon(icon(glyph))
        .tooltip(label.clone())
        .accessibility_label(label)
}

fn open_settings_button(
    id: &'static str,
    primary: bool,
    p: Palette,
    cx: &Context<AssistantPanel>,
) -> Button {
    if primary {
        crate::widgets::settings_primary_button(id)
    } else {
        crate::widgets::settings_button(id, p, cx)
    }
    .rounded(px(PILL))
    .label(i18n::t("assistant-open-settings"))
    .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::OpenSettings)))
}

/// A clickable row with an icon, used by the suggestions.
fn list_row(id: impl Into<ElementId>, glyph: &str, label: String, p: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(PAD))
        .py(px(10.))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(gpui::transparent_black())
        .bg(p.rail.opacity(0.55))
        .cursor_pointer()
        .tab_index(0)
        .hover(|d| d.bg(p.hover))
        .active(|d| d.bg(p.selected))
        .focus_visible(|d| d.border_color(p.accent))
        .child(
            icon(glyph)
                .size(px(14.))
                .flex_shrink_0()
                .text_color(p.accent),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .whitespace_normal()
                .text_size(rem_px(12.5))
                .child(label),
        )
}

impl Render for AssistantPanel {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_app(cx);
        let root = col()
            .size_full()
            .bg(p.bg)
            .text_size(rem_px(13.))
            .track_focus(&self.focus)
            .on_action(cx.listener(|s, _: &crate::Dismiss, w, cx| {
                if s.close_peek(cx) {
                } else if s.view == View::Chat && s.editing.is_some() {
                    s.cancel_edit(w, cx);
                } else if s.view == View::Chat {
                    cx.emit(Event::Close);
                } else {
                    s.show(View::Chat, w, cx);
                }
            }));
        if self.popped {
            // GPUI does not clip to rounded corners: what paints there must round too.
            let radii = crate::design::window_frame_radii(w, cx);
            return root
                .rounded_tl(radii.top_left)
                .rounded_tr(radii.top_right)
                .rounded_bl(radii.bottom_left)
                .rounded_br(radii.bottom_right)
                .on_action(
                    cx.listener(|s, _: &crate::ToggleSidebar, w, cx| s.toggle_sidebar(w, cx)),
                )
                .child(self.desktop(p, w, cx));
        }
        let body = match self.view {
            View::Chat => self.chat(p, cx),
            View::History => self.history(p, w, cx),
            View::Settings => self.preferences(p, cx),
        }
        .px(px(GUTTER));
        // A flex child shrinks to the viewport by default, which would flatten a long
        // conversation instead of letting it scroll.
        let body = body.flex_shrink_0();
        let body = if cx.reduce_motion() {
            body.into_any_element()
        } else {
            body.with_animation(
                (self.view.key(), self.current),
                Animation::new(Duration::from_millis(180)).with_easing(gpui::ease_in_out),
                |d, t| d.opacity(t),
            )
            .into_any_element()
        };
        let jump = self.view == View::Chat
            && !self.conversations[self.current].turns.is_empty()
            && !self.at_bottom();
        root.child(self.header(p, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(scroll_area(&self.scroll).child(body))
                    .vertical_scrollbar(&self.scroll)
                    .when(jump, |d| {
                        let label = i18n::t("assistant-jump");
                        d.child(
                            div()
                                .absolute()
                                .bottom(px(GAP))
                                .right(px(GUTTER))
                                .rounded(px(PILL))
                                .border_1()
                                .border_color(p.line)
                                .bg(p.elevated)
                                .child(
                                    round_button(
                                        "assistant-jump",
                                        "arrow-down",
                                        label,
                                        false,
                                        p,
                                        cx,
                                    )
                                    .on_click(cx.listener(
                                        |s, _, _, cx| {
                                            s.scroll.scroll_to_bottom();
                                            cx.notify();
                                        },
                                    )),
                                ),
                        )
                    }),
            )
            .when(self.view == View::Chat, |d| {
                d.child(self.composer(p, w, cx))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{HINTS, Hint, MAX_WIDTH, MIN_WIDTH, panel_width};
    use gpui::AssetSource;

    #[test]
    fn the_hint_alternates_with_the_invitation_and_goes_through_all() {
        let mut hint = Hint::default();
        let mut seen = Vec::new();
        for turn in 0..2 * HINTS.len() {
            assert_eq!(hint.key() == "assistant-placeholder", turn % 2 == 0);
            seen.push(hint.key());
            hint.advance();
        }
        assert!(HINTS.iter().all(|h| seen.contains(h)));
        assert_eq!(hint.shown, 0);
    }

    #[test]
    fn every_icon_the_panel_names_exists() {
        let sources = [
            include_str!("mod.rs"),
            include_str!("cards.rs"),
            include_str!("composer.rs"),
            include_str!("own.rs"),
            include_str!("desktop.rs"),
            include_str!("failure.rs"),
            include_str!("plan_card.rs"),
            include_str!("interact.rs"),
            include_str!("messages.rs"),
            include_str!("past.rs"),
            include_str!("preferences.rs"),
            include_str!("../clippy_settings.rs"),
        ];
        let mut names = Vec::new();
        for source in sources {
            // `button(` also covers the local helpers that take the glyph second.
            for (marker, argument) in [("icon(", 0), ("button(", 1)] {
                for call in source.split(marker).skip(1) {
                    // The wanted argument, skipping commas inside a tuple id.
                    let (mut depth, mut seen, mut rest) = (0, 0, call);
                    for (at, c) in call.char_indices() {
                        if seen == argument {
                            break;
                        }
                        match c {
                            '(' => depth += 1,
                            ')' => depth -= 1,
                            ',' if depth == 0 => {
                                seen += 1;
                                rest = &call[at + 1..];
                            }
                            _ => {}
                        }
                    }
                    if seen != argument {
                        continue;
                    }
                    if let Some(name) = rest.trim_start().strip_prefix('"')
                        && let Some((name, _)) = name.split_once('"')
                        && !name.is_empty()
                        && name
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                    {
                        names.push(name);
                    }
                }
            }
        }
        assert!(names.contains(&"trash"));
        for name in names {
            let path = format!("icons/{name}.svg");
            assert!(
                crate::design::Assets.load(&path).is_ok_and(|a| a.is_some()),
                "{path}"
            );
        }
    }

    #[test]
    fn the_panel_never_squeezes_the_page_beyond_its_minimum() {
        assert_eq!(panel_width(360., 1280., 62.), 360.);
        assert_eq!(panel_width(2000., 1920., 62.), MAX_WIDTH);
        assert_eq!(panel_width(0., 1280., 62.), MIN_WIDTH);
        assert_eq!(panel_width(560., 900., 62.), 438.);
        // At the smallest window the panel keeps its own minimum.
        assert_eq!(panel_width(360., 720., 62.), MIN_WIDTH);
    }
}
