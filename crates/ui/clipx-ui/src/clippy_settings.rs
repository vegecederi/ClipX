//! The "Clippy" settings page: provider, model, key and reply options.
//!
//! Keys go from the field to the system's credential store and are never written to the
//! settings. The store and the network are only touched off the UI thread.

use super::*;
use crate::{
    panel::{choices, settings_group},
    settings::on_own_frame,
    widgets::{settings_button, settings_field, settings_icon_button, settings_primary_button},
};
use clipx_ai::{ModelInfo, Secret};
use clipx_core::assistant::AiProvider;
use clipx_platform::secrets::{self, SecretError};
use gpui_component::scroll::ScrollableElement;
use gpui_component::{
    input::{Textarea, TextareaState},
    switch::Switch,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    Ai(clipx_ai::Error),
    Store(SecretError),
}

impl Failure {
    pub(crate) fn text(self) -> String {
        use clipx_ai::Error as E;
        let key = match self {
            Self::Store(SecretError::Unavailable) => "clippy-error-store",
            Self::Store(SecretError::Failed) => "clippy-error-store-failed",
            Self::Ai(E::Cancelled) => "assistant-notice-stopped",
            Self::Ai(E::ContextTooLong) => "clippy-error-context",
            Self::Ai(E::ToolsUnsupported) => "clippy-error-tools",
            Self::Ai(E::MissingKey) => "clippy-error-missing-key",
            Self::Ai(E::InvalidKey) => "clippy-error-invalid-key",
            Self::Ai(E::InvalidUrl) => "clippy-error-invalid-url",
            Self::Ai(E::InsecureUrl) => "clippy-error-insecure-url",
            Self::Ai(E::InvalidModel) => "clippy-error-invalid-model",
            Self::Ai(E::Unreachable) => "clippy-error-unreachable",
            Self::Ai(E::Timeout) => "clippy-error-timeout",
            Self::Ai(E::Unauthorized) => "clippy-error-unauthorized",
            Self::Ai(E::Forbidden) => "clippy-error-forbidden",
            Self::Ai(E::ModelNotFound) => "clippy-error-model",
            Self::Ai(E::NotFound) => "clippy-error-not-found",
            Self::Ai(E::RateLimited { retry_after }) => {
                return match retry_after {
                    Some(seconds) => i18n::t_args(
                        "clippy-error-rate-limit-wait",
                        &[("seconds", seconds.to_string().into())],
                    ),
                    None => i18n::t("clippy-error-rate-limit"),
                };
            }
            Self::Ai(E::Server(status) | E::Rejected(status)) => {
                return i18n::t_args(
                    "clippy-error-status",
                    &[("status", status.to_string().into())],
                );
            }
            Self::Ai(E::BadResponse) => "clippy-error-response",
        };
        i18n::t(key)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Progress {
    #[default]
    Idle,
    Busy,
    Done,
    Failed(Failure),
}

/// The fields of the page and what is known about the selected provider.
pub(crate) struct ClippyForm {
    model: Field,
    filter: Field,
    url: Field,
    key: Field,
    temperature: Field,
    max_tokens: Field,
    instructions: Entity<TextareaState>,
    pub(crate) models: Vec<ModelInfo>,
    listing: Progress,
    test: Progress,
    /// The model list's position.
    scroll: ScrollHandle,
    /// `None` until the credential store has been asked.
    pub(crate) key_stored: Option<bool>,
    key_error: Option<Failure>,
    replacing: bool,
    revealed: Option<String>,
    show_typed: bool,
    /// Answers for an earlier provider or address are dropped.
    generation: u64,
    lookup: Option<Task<()>>,
}

pub(crate) fn parse_temperature(text: &str, max: f32) -> Option<Option<f32>> {
    let text = text.trim().replace(',', ".");
    if text.is_empty() {
        return Some(None);
    }
    let value: f32 = text.parse().ok()?;
    (0. ..=max).contains(&value).then_some(Some(value))
}

pub(crate) fn parse_max_tokens(text: &str) -> Option<Option<u32>> {
    let text = text.trim();
    if text.is_empty() {
        return Some(None);
    }
    let value: u32 = text.parse().ok()?;
    (1..=1_000_000).contains(&value).then_some(Some(value))
}

/// The key to send: what is being typed, else the stored one.
fn resolve_key(
    provider: AiProvider,
    account: &str,
    typed: &str,
) -> Result<Option<Secret>, Failure> {
    if !provider.uses_api_key() {
        return Ok(None);
    }
    if let Some(key) = Secret::new(typed) {
        return Ok(Some(key));
    }
    match secrets::get(account) {
        Ok(stored) => Ok(stored.and_then(Secret::new)),
        // A server without authentication still works without a credential store.
        Err(_) if !provider.requires_api_key() => Ok(None),
        Err(error) => Err(Failure::Store(error)),
    }
}

impl ClippyForm {
    /// The examples follow a change of language.
    pub(crate) fn sync_placeholders(&self, w: &mut Window, cx: &mut App) {
        for (field, key) in [
            (&self.temperature, "clippy-temperature-example"),
            (&self.max_tokens, "clippy-max-tokens-example"),
        ] {
            field.update(cx, |input, cx| input.set_placeholder(i18n::t(key), w, cx));
        }
        self.instructions.update(cx, |input, cx| {
            input.set_placeholder(i18n::t("clippy-instructions-example"), w, cx)
        });
    }

    pub(crate) fn new(prefs: &Settings, w: &mut Window, cx: &mut Context<Screen>) -> Self {
        let clippy = &prefs.clippy;
        let provider = clippy.provider;
        let model_init = clippy.model();
        let url_init = provider
            .map(|p| clippy.prefs(p).base_url)
            .unwrap_or_default();
        let temperature_init = clippy
            .temperature
            .map(|t| t.to_string())
            .unwrap_or_default();
        let tokens_init = clippy
            .max_output_tokens
            .map(|t| t.to_string())
            .unwrap_or_default();
        let instructions_init = clippy.system_instructions.clone();
        let mut field = |value: String| cx.new(|cx| InputState::new(w, cx).default_value(value));
        let model = field(model_init);
        let filter = field(String::new());
        let url = field(url_init);
        let mut example = |value: String, key: &str| {
            let placeholder = i18n::t(key);
            cx.new(|cx| {
                InputState::new(w, cx)
                    .default_value(value)
                    .placeholder(placeholder)
            })
        };
        let temperature = example(temperature_init, "clippy-temperature-example");
        let max_tokens = example(tokens_init, "clippy-max-tokens-example");
        let key = cx.new(|cx| InputState::new(w, cx).masked(true));
        let instructions = cx.new(|cx| {
            TextareaState::new(w, cx)
                .auto_grow(3, 8)
                .default_value(instructions_init)
                .placeholder(i18n::t("clippy-instructions-example"))
        });

        cx.subscribe_in(&model, w, |s, field, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change)
                && let Some(provider) = s.prefs.clippy.provider
            {
                let value = field.read(cx).value().trim().to_string();
                s.prefs.clippy.prefs_mut(provider).model = value;
                s.clippy.test = Progress::Idle;
                s.save(cx);
            }
        })
        .detach();
        cx.subscribe_in(&filter, w, |_, _, _: &InputEvent, _, cx| cx.notify())
            .detach();
        cx.subscribe_in(&url, w, |s, field, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change)
                && let Some(provider) = s.prefs.clippy.provider
            {
                let value = field.read(cx).value().trim().to_string();
                // Only an address is saved: never credentials pasted into it.
                if value.is_empty()
                    || clipx_ai::connect(provider, &value, None).is_ok()
                    || !provider.has_base_url()
                {
                    s.prefs.clippy.prefs_mut(provider).base_url = value;
                    s.forget_provider_answers();
                    // Each address has its own key; look it up once typing pauses.
                    s.check_clippy_key(Duration::from_millis(600), cx);
                    s.save(cx);
                }
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(&key, w, |s, _, ev: &InputEvent, w, cx| match ev {
            InputEvent::PressEnter { .. } => s.save_clippy_key(w, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        })
        .detach();
        cx.subscribe_in(&temperature, w, |s, field, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                let max = s.clippy_max_temperature().unwrap_or(2.);
                if let Some(value) = parse_temperature(&field.read(cx).value(), max) {
                    s.prefs.clippy.temperature = value;
                    s.save(cx);
                }
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(&max_tokens, w, |s, field, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                if let Some(value) = parse_max_tokens(&field.read(cx).value()) {
                    s.prefs.clippy.max_output_tokens = value;
                    s.save(cx);
                }
                cx.notify();
            }
        })
        .detach();
        cx.subscribe_in(&instructions, w, |s, field, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                s.prefs.clippy.system_instructions = field.read(cx).value().to_string();
                s.save(cx);
            }
        })
        .detach();

        Self {
            model,
            filter,
            url,
            key,
            temperature,
            max_tokens,
            instructions,
            models: Vec::new(),
            listing: Progress::Idle,
            test: Progress::Idle,
            scroll: ScrollHandle::new(),
            key_stored: None,
            key_error: None,
            replacing: false,
            revealed: None,
            show_typed: false,
            generation: 0,
            lookup: None,
        }
    }
}

impl Screen {
    fn forget_provider_answers(&mut self) {
        let form = &mut self.clippy;
        form.generation += 1;
        form.models.clear();
        form.listing = Progress::Idle;
        form.test = Progress::Idle;
        form.key_stored = None;
        form.key_error = None;
        form.replacing = false;
        form.revealed = None;
    }

    /// Asks the credential store whether the selected provider has a key.
    fn check_clippy_key(&mut self, delay: Duration, cx: &mut Context<Self>) {
        let Some(provider) = self.prefs.clippy.provider.filter(|p| p.uses_api_key()) else {
            self.clippy.lookup = None;
            return;
        };
        let account = self.prefs.clippy.credential_account(provider);
        let generation = self.clippy.generation;
        self.clippy.lookup = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let found = cx
                .background_executor()
                .spawn(async move { secrets::get(&account).map(|key| key.is_some()) })
                .await;
            let _ = this.update(cx, |s, cx| {
                if s.clippy.generation != generation {
                    return;
                }
                match found {
                    Ok(stored) => s.clippy.key_stored = Some(stored),
                    Err(error) => {
                        s.clippy.key_stored = Some(false);
                        s.clippy.key_error = Some(Failure::Store(error));
                    }
                }
                s.sync_assistant(cx);
                cx.notify();
            });
        }));
    }

    /// Called when the page is shown: hides any revealed key and refreshes what is known.
    pub(crate) fn ensure_clippy_loaded(&mut self, cx: &mut Context<Self>) {
        self.clippy.revealed = None;
        self.clippy.show_typed = false;
        self.clippy.replacing = false;
        self.clippy.key_error = None;
        self.check_clippy_key(Duration::ZERO, cx);
        cx.notify();
    }

    fn select_clippy_provider(
        &mut self,
        provider: AiProvider,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prefs.clippy.provider = Some(provider);
        self.forget_provider_answers();
        let prefs = self.prefs.clippy.prefs(provider);
        let fields = [
            (&self.clippy.model, prefs.model),
            (&self.clippy.url, prefs.base_url),
            (&self.clippy.filter, String::new()),
            (&self.clippy.key, String::new()),
        ];
        for (field, value) in fields {
            field.update(cx, |input, cx| input.set_value(value, w, cx));
        }
        self.check_clippy_key(Duration::ZERO, cx);
        self.save(cx);
    }

    /// The model picked here or in the panel.
    pub(crate) fn pick_clippy_model(
        &mut self,
        model: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(provider) = self.prefs.clippy.provider else {
            return;
        };
        self.clippy
            .model
            .update(cx, |input, cx| input.set_value(model.clone(), w, cx));
        self.prefs.clippy.prefs_mut(provider).model = model;
        self.clippy.test = Progress::Idle;
        self.save(cx);
    }

    fn save_clippy_key(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(provider) = self.prefs.clippy.provider.filter(|p| p.uses_api_key()) else {
            return;
        };
        let Some(key) = Secret::new(self.clippy.key.read(cx).value()) else {
            return;
        };
        let account = self.prefs.clippy.credential_account(provider);
        let generation = self.clippy.generation;
        let write = cx
            .background_executor()
            .spawn(async move { secrets::set(&account, key.expose()) });
        cx.spawn_in(w, async move |this, cx| {
            let result = write.await;
            let _ = this.update_in(cx, |s, w, cx| {
                if s.clippy.generation != generation {
                    return;
                }
                match result {
                    Ok(()) => {
                        s.clippy
                            .key
                            .update(cx, |input, cx| input.set_value("", w, cx));
                        s.clippy.key_stored = Some(true);
                        s.clippy.key_error = None;
                        s.clippy.replacing = false;
                        s.clippy.revealed = None;
                        s.clippy.test = Progress::Idle;
                        s.sync_assistant(cx);
                    }
                    // The typed key stays in the field to try again.
                    Err(error) => s.clippy.key_error = Some(Failure::Store(error)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn remove_clippy_key(&mut self, cx: &mut Context<Self>) {
        let Some(provider) = self.prefs.clippy.provider else {
            return;
        };
        let account = self.prefs.clippy.credential_account(provider);
        let generation = self.clippy.generation;
        let delete = cx
            .background_executor()
            .spawn(async move { secrets::delete(&account) });
        cx.spawn(async move |this, cx| {
            let result = delete.await;
            let _ = this.update(cx, |s, cx| {
                if s.clippy.generation != generation {
                    return;
                }
                match result {
                    Ok(()) => {
                        s.clippy.key_stored = Some(false);
                        s.clippy.key_error = None;
                        s.clippy.revealed = None;
                        s.clippy.test = Progress::Idle;
                        s.sync_assistant(cx);
                    }
                    Err(error) => s.clippy.key_error = Some(Failure::Store(error)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn toggle_clippy_reveal(&mut self, cx: &mut Context<Self>) {
        if self.clippy.revealed.take().is_some() {
            cx.notify();
            return;
        }
        let Some(provider) = self.prefs.clippy.provider else {
            return;
        };
        let account = self.prefs.clippy.credential_account(provider);
        let generation = self.clippy.generation;
        let read = cx
            .background_executor()
            .spawn(async move { secrets::get(&account) });
        cx.spawn(async move |this, cx| {
            let result = read.await;
            let _ = this.update(cx, |s, cx| {
                if s.clippy.generation != generation {
                    return;
                }
                match result {
                    Ok(key) => {
                        s.clippy.key_stored = Some(key.is_some());
                        s.clippy.revealed = key;
                    }
                    Err(error) => s.clippy.key_error = Some(Failure::Store(error)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Lists the provider's models, or tests the chosen one.
    fn ask_clippy_provider(&mut self, test: bool, cx: &mut Context<Self>) {
        let Some(provider) = self.prefs.clippy.provider else {
            return;
        };
        let model = self.prefs.clippy.model();
        let base = self.prefs.clippy.base_url(provider);
        // An address being typed that was not accepted must not test the saved one.
        let typed_url = self.clippy.url.read(cx).value().trim().to_string();
        let account = self.prefs.clippy.credential_account(provider);
        let typed = self.clippy.key.read(cx).value().to_string();
        let generation = self.clippy.generation;
        if test {
            self.clippy.test = Progress::Busy;
        } else {
            self.clippy.listing = Progress::Busy;
        }
        cx.notify();
        let request = cx.background_executor().spawn(async move {
            if provider.has_base_url() && !typed_url.is_empty() {
                clipx_ai::connect(provider, &typed_url, None).map_err(Failure::Ai)?;
            }
            let key = resolve_key(provider, &account, &typed)?;
            let client = clipx_ai::connect(provider, &base, key).map_err(Failure::Ai)?;
            if test {
                client.check(&model).map(|m| vec![m]).map_err(Failure::Ai)
            } else {
                client.models().map_err(Failure::Ai)
            }
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |s, cx| {
                if s.clippy.generation != generation {
                    return;
                }
                let progress = match result {
                    Ok(models) => {
                        if !test {
                            s.clippy.models = models;
                            s.sync_assistant(cx);
                        }
                        Progress::Done
                    }
                    Err(failure) => Progress::Failed(failure),
                };
                if test {
                    s.clippy.test = progress;
                } else {
                    s.clippy.listing = progress;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn clippy_max_temperature(&self) -> Option<f32> {
        let provider = self.prefs.clippy.provider?;
        let model = self.prefs.clippy.model();
        self.clippy
            .models
            .iter()
            .find(|m| m.id == model)
            .and_then(|m| m.max_temperature)
            .or_else(|| clipx_ai::max_temperature(provider, &model))
    }

    fn clippy_key_row(&self, p: Palette, cx: &Context<Self>) -> Div {
        let form = &self.clippy;
        let stored = form.key_stored == Some(true);
        let entering = !stored || form.replacing;
        let typed = !form.key.read(cx).value().is_empty();
        let controls = row().gap(px(6.)).flex_wrap().justify_end();
        let controls = if form.key_stored.is_none() {
            controls.child(caption(i18n::t("clippy-key-checking"), p))
        } else if entering {
            let show = form.show_typed;
            controls
                .child(
                    settings_field(false, p).w(px(230.)).child(clipboard::input(
                        &form.key,
                        Input::new(&form.key)
                            .small()
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false),
                    )),
                )
                .child(
                    settings_icon_button(
                        "clippy-key-eye",
                        if show { "eye-off" } else { "eye" },
                        p,
                        cx,
                    )
                    .accessibility_label(i18n::t("clippy-key-show"))
                    .tooltip(i18n::t("clippy-key-show"))
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.clippy.show_typed = !s.clippy.show_typed;
                        let masked = !s.clippy.show_typed;
                        s.clippy
                            .key
                            .update(cx, |input, cx| input.set_masked(masked, w, cx));
                    })),
                )
                .child(
                    settings_primary_button("clippy-key-save")
                        .label(i18n::t("clippy-key-save"))
                        .disabled(!typed)
                        .on_click(cx.listener(|s, _, w, cx| s.save_clippy_key(w, cx))),
                )
                .when(stored, |d| {
                    d.child(
                        settings_button("clippy-key-cancel", p, cx)
                            .label(i18n::t("clippy-key-cancel"))
                            .on_click(cx.listener(|s, _, w, cx| {
                                s.clippy.replacing = false;
                                s.clippy
                                    .key
                                    .update(cx, |input, cx| input.set_value("", w, cx));
                                cx.notify();
                            })),
                    )
                })
        } else {
            controls
                .child(
                    settings_button("clippy-key-reveal", p, cx)
                        .icon(
                            icon(if form.revealed.is_some() {
                                "eye-off"
                            } else {
                                "eye"
                            })
                            .size(px(14.)),
                        )
                        .label(i18n::t(if form.revealed.is_some() {
                            "clippy-key-hide"
                        } else {
                            "clippy-key-show"
                        }))
                        .on_click(cx.listener(|s, _, _, cx| s.toggle_clippy_reveal(cx))),
                )
                .child(
                    settings_button("clippy-key-replace", p, cx)
                        .label(i18n::t("clippy-key-replace"))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.clippy.replacing = true;
                            s.clippy.revealed = None;
                            cx.notify();
                        })),
                )
                .child(
                    settings_button("clippy-key-remove", p, cx)
                        .label(i18n::t("clippy-key-remove"))
                        .on_click(cx.listener(|s, _, _, cx| s.remove_clippy_key(cx))),
                )
        };
        let header = Self::preference("clippy-api-key", false, controls, p, cx, |_, _, _| {});
        col()
            .flex_shrink_0()
            .child(header)
            .when(stored && !form.replacing, |d| {
                let text = form
                    .revealed
                    .clone()
                    .unwrap_or_else(|| format!("••••••••  {}", i18n::t("clippy-key-stored")));
                d.child(
                    note_row(p)
                        .font_family(mono_font(cx))
                        .text_color(p.text_secondary)
                        .child(text),
                )
            })
            .when_some(form.key_error, |d, error| {
                d.child(note_row(p).text_color(p.bad).child(error.text()))
            })
    }

    fn clippy_model_rows(&self, p: Palette, cx: &Context<Self>) -> Div {
        let form = &self.clippy;
        let selected = self.prefs.clippy.model();
        let busy = form.listing == Progress::Busy;
        let model = Self::preference(
            "clippy-model",
            false,
            row()
                .gap(px(6.))
                .child(
                    settings_field(false, p)
                        .w(px(250.))
                        .font_family(mono_font(cx))
                        .child(clipboard::input(
                            &form.model,
                            Input::new(&form.model)
                                .small()
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false),
                        )),
                )
                .child(
                    settings_button("clippy-model-refresh", p, cx)
                        .icon(icon("refresh-cw").size(px(14.)))
                        .label(i18n::t("clippy-model-refresh"))
                        .disabled(busy)
                        .on_click(cx.listener(|s, _, _, cx| s.ask_clippy_provider(false, cx))),
                ),
            p,
            cx,
            |_, _, _| {},
        );
        let verified = form.models.iter().find(|m| m.id == selected).map_or_else(
            || {
                self.prefs
                    .clippy
                    .provider
                    .is_some_and(|p| clipx_ai::verified_by_name(p, &selected))
            },
            |m| m.verified,
        );
        let body =
            col()
                .flex_shrink_0()
                .child(model)
                .when(!selected.is_empty() && !verified, |d| {
                    d.child(
                        note_row(p)
                            .text_color(p.warn)
                            .child(icon("circle-alert").size(px(14.)).text_color(p.warn))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .whitespace_normal()
                                    .child(i18n::t("clippy-model-unverified")),
                            ),
                    )
                });
        match form.listing {
            Progress::Idle => body,
            Progress::Busy => body.child(
                note_row(p)
                    .child(spinner_icon(p))
                    .child(i18n::t("clippy-model-loading")),
            ),
            Progress::Failed(failure) => {
                body.child(note_row(p).text_color(p.bad).child(failure.text()))
            }
            Progress::Done if form.models.is_empty() => {
                body.child(note_row(p).child(i18n::t("clippy-model-none")))
            }
            Progress::Done => {
                let query = form.filter.read(cx).value().trim().to_lowercase();
                let rows: Vec<_> = form
                    .models
                    .iter()
                    .filter(|m| {
                        m.id.to_lowercase().contains(&query)
                            || m.name.to_lowercase().contains(&query)
                    })
                    .enumerate()
                    .map(|(index, m)| {
                        let id = m.id.clone();
                        let chosen = m.id == selected;
                        model_row(index, m, chosen, p, cx).on_click(
                            cx.listener(move |s, _, w, cx| s.pick_clippy_model(id.clone(), w, cx)),
                        )
                    })
                    .collect();
                let empty = rows.is_empty();
                // The field stays put; only the list under it scrolls.
                body.child(
                    col()
                        .w_full()
                        .px_4()
                        .py(px(10.))
                        .gap(px(8.))
                        .border_b_1()
                        .border_color(p.line.opacity(0.45))
                        .child(
                            settings_field(false, p).w_full().child(clipboard::input(
                                &form.filter,
                                Input::new(&form.filter)
                                    .small()
                                    .appearance(false)
                                    .bordered(false)
                                    .focus_bordered(false)
                                    .prefix(icon("search").size(px(13.)).text_color(p.dim)),
                            )),
                        )
                        .child(
                            div()
                                .w_full()
                                .rounded(px(8.))
                                .border_1()
                                .border_color(p.line.opacity(0.6))
                                .bg(p.rail)
                                .overflow_hidden()
                                .when(empty, |d| {
                                    d.child(
                                        col()
                                            .w_full()
                                            .items_center()
                                            .px(px(12.))
                                            .py(px(22.))
                                            .gap(px(6.))
                                            .text_color(p.dim)
                                            .child(icon("search-x").size(px(18.)).text_color(p.dim))
                                            .child(
                                                div()
                                                    .w_full()
                                                    .text_center()
                                                    .whitespace_normal()
                                                    .text_size(rem_px(SECONDARY))
                                                    .child(i18n::t("clippy-model-no-match")),
                                            ),
                                    )
                                })
                                .when(!empty, |d| {
                                    d.child(
                                        div()
                                            .relative()
                                            .w_full()
                                            // While it can scroll it takes the pointer,
                                            // so the wheel leaves the page behind alone.
                                            .when(form.scroll.max_offset().y > px(0.), |d| {
                                                d.occlude()
                                            })
                                            .child(
                                                col()
                                                    .id("clippy-model-list")
                                                    .w_full()
                                                    .max_h(rem_px(MODEL_LIST_HEIGHT))
                                                    .p(px(4.))
                                                    .gap(px(2.))
                                                    .overflow_y_scroll()
                                                    .track_scroll(&form.scroll)
                                                    .children(rows),
                                            )
                                            .vertical_scrollbar(&form.scroll),
                                    )
                                }),
                        ),
                )
            }
        }
    }

    fn clippy_test_row(&self, p: Palette, cx: &Context<Self>) -> Div {
        let test = self.clippy.test;
        let row_ = Self::preference(
            "clippy-test",
            false,
            settings_button("clippy-test", p, cx)
                .icon(icon("activity").size(px(14.)))
                .label(i18n::t("clippy-test-button"))
                .disabled(test == Progress::Busy)
                .on_click(cx.listener(|s, _, _, cx| s.ask_clippy_provider(true, cx))),
            p,
            cx,
            |_, _, _| {},
        );
        let body = col().flex_shrink_0().child(row_);
        match test {
            Progress::Idle => body,
            Progress::Busy => body.child(
                note_row(p)
                    .child(spinner_icon(p))
                    .child(i18n::t("clippy-test-running")),
            ),
            Progress::Done => body.child(
                note_row(p)
                    .text_color(p.ok)
                    .child(icon("circle-check").size(px(14.)).text_color(p.ok))
                    .child(i18n::t("clippy-test-ok")),
            ),
            Progress::Failed(failure) => body.child(
                note_row(p)
                    .text_color(p.bad)
                    .child(icon("circle-alert").size(px(14.)).text_color(p.bad))
                    .child(div().min_w_0().whitespace_normal().child(failure.text())),
            ),
        }
    }

    pub(crate) fn clippy_sections(&self, p: Palette, cx: &Context<Self>) -> Vec<Div> {
        let clippy = &self.prefs.clippy;
        let provider = clippy.provider;
        let group = |title: &str, body: Div| {
            settings_group(i18n::t(title), body.flex_shrink_0(), None, p, cx)
        };
        let switch = |id: &'static str, value: bool, apply: fn(&mut Settings, bool)| {
            Switch::new(SharedString::from(format!("switch-{id}")))
                .checked(value)
                .color(p.accent)
                .accessibility_label(crate::settings_registry::label(id))
                .tab_stop(true)
                .on_change(cx.listener(move |s, value: &bool, _, cx| {
                    apply(&mut s.prefs, *value);
                    s.save(cx);
                }))
        };

        let general = on_own_frame(|| {
            let enabled = Self::preference(
                "clippy-enabled",
                !clippy.enabled,
                switch("clippy-enabled", clippy.enabled, |s, v| {
                    s.clippy.enabled = v
                }),
                p,
                cx,
                |s, _, cx| {
                    s.prefs.clippy.enabled = true;
                    s.save(cx);
                },
            );
            let confirm = Self::preference(
                "clippy-confirm",
                !clippy.confirm_actions,
                switch("clippy-confirm", clippy.confirm_actions, |s, v| {
                    s.clippy.confirm_actions = v
                }),
                p,
                cx,
                |s, _, cx| {
                    s.prefs.clippy.confirm_actions = true;
                    s.save(cx);
                },
            );
            let separate = Self::preference(
                "clippy-separate-window",
                clippy.separate_window,
                switch("clippy-separate-window", clippy.separate_window, |s, v| {
                    s.clippy.separate_window = v
                }),
                p,
                cx,
                |s, _, cx| {
                    s.prefs.clippy.separate_window = false;
                    s.save(cx);
                },
            );
            group(
                "clippy-section-assistant",
                col().child(enabled).child(confirm).child(separate),
            )
        });

        let connection = on_own_frame(|| {
            let label = provider
                .map(|p| p.name().to_string())
                .unwrap_or_else(|| i18n::t("clippy-provider-choose"));
            let weak_choices = choices(
                "clippy-provider",
                label,
                AiProvider::ALL.iter().map(|p| p.name().into()).collect(),
                cx,
                |s, index, w, cx| {
                    if let Some(provider) = AiProvider::ALL.get(index) {
                        s.select_clippy_provider(*provider, w, cx);
                    }
                },
            );
            let mut body = col().child(Self::preference(
                "clippy-provider",
                false,
                weak_choices,
                p,
                cx,
                |_, _, _| {},
            ));
            let Some(provider) = provider else {
                return group("clippy-section-provider", body);
            };
            if provider.has_base_url() {
                let typed = self.clippy.url.read(cx).value().trim().to_string();
                let invalid =
                    !typed.is_empty() && clipx_ai::connect(provider, &typed, None).is_err();
                body = body.child(Self::preference(
                    "clippy-base-url",
                    !clippy.prefs(provider).base_url.is_empty(),
                    settings_field(invalid, p)
                        .w(px(300.))
                        .font_family(mono_font(cx))
                        .child(clipboard::input(
                            &self.clippy.url,
                            Input::new(&self.clippy.url)
                                .small()
                                .appearance(false)
                                .bordered(false)
                                .focus_bordered(false),
                        )),
                    p,
                    cx,
                    |s, w, cx| {
                        let Some(provider) = s.prefs.clippy.provider else {
                            return;
                        };
                        s.prefs.clippy.prefs_mut(provider).base_url.clear();
                        s.clippy
                            .url
                            .update(cx, |input, cx| input.set_value("", w, cx));
                        s.forget_provider_answers();
                        s.check_clippy_key(Duration::ZERO, cx);
                        s.save(cx);
                    },
                ));
                let used = clippy.base_url(provider);
                body = body.child(note_row(p).child(if used.is_empty() {
                    i18n::t("clippy-url-required")
                } else {
                    i18n::t_args("clippy-url-used", &[("url", used.into())])
                }));
            }
            if provider.uses_api_key() {
                body = body.child(on_own_frame(|| self.clippy_key_row(p, cx)));
            }
            body = body
                .child(on_own_frame(|| self.clippy_model_rows(p, cx)))
                .child(on_own_frame(|| self.clippy_test_row(p, cx)));
            group("clippy-section-provider", body)
        });

        let replies = on_own_frame(|| {
            let mut body = col();
            if let Some(max) = self.clippy_max_temperature() {
                let invalid =
                    parse_temperature(&self.clippy.temperature.read(cx).value(), max).is_none();
                body = body.child(number_row(
                    "clippy-temperature",
                    &self.clippy.temperature,
                    invalid,
                    clippy.temperature.is_some(),
                    p,
                    cx,
                    |s| {
                        s.prefs.clippy.temperature = None;
                        s.clippy.temperature.clone()
                    },
                ));
            }
            if provider.is_some() {
                let invalid = parse_max_tokens(&self.clippy.max_tokens.read(cx).value()).is_none();
                body = body.child(number_row(
                    "clippy-max-tokens",
                    &self.clippy.max_tokens,
                    invalid,
                    clippy.max_output_tokens.is_some(),
                    p,
                    cx,
                    |s| {
                        s.prefs.clippy.max_output_tokens = None;
                        s.clippy.max_tokens.clone()
                    },
                ));
            }
            let instructions = Self::preference(
                "clippy-instructions",
                !clippy.system_instructions.is_empty(),
                div(),
                p,
                cx,
                |s, w, cx| {
                    s.prefs.clippy.system_instructions.clear();
                    s.clippy
                        .instructions
                        .update(cx, |input, cx| input.set_value("", w, cx));
                    s.save(cx);
                },
            );
            body = body.child(instructions).child(
                div().w_full().px_4().py(px(10.)).child(
                    div()
                        .w_full()
                        .px(px(4.))
                        .py(px(3.))
                        .rounded(px(crate::widgets::CONTROL_RADIUS))
                        .border_1()
                        .border_color(p.line)
                        .bg(p.bg)
                        .in_focus(|d| d.border_color(p.accent))
                        .child(crate::clipboard::multiline(
                            &self.clippy.instructions,
                            Textarea::new(&self.clippy.instructions)
                                .appearance(false)
                                .bordered(false)
                                .aria_label(crate::settings_registry::label("clippy-instructions")),
                        )),
                ),
            );
            group("clippy-section-replies", body)
        });

        vec![general, connection, replies]
    }
}

/// A short, optional number. Empty leaves the choice to the provider.
fn number_row(
    id: &'static str,
    field: &Field,
    invalid: bool,
    changed: bool,
    p: Palette,
    cx: &Context<Screen>,
    clear: fn(&mut Screen) -> Field,
) -> Div {
    Screen::preference(
        id,
        changed,
        settings_field(invalid, p)
            .w(rem_px(112.))
            .font_family(mono_font(cx))
            .child(clipboard::input(
                field,
                Input::new(field)
                    .small()
                    .appearance(false)
                    .bordered(false)
                    .focus_bordered(false),
            )),
        p,
        cx,
        move |s, w, cx| {
            clear(s).update(cx, |input, cx| input.set_value("", w, cx));
            s.save(cx);
        },
    )
}

/// A line under a row for its state or a clarification.
/// How tall the list of models grows before it scrolls.
const MODEL_LIST_HEIGHT: f32 = 264.;

/// One model: its commercial name over the identifier sent to the provider.
fn model_row(index: usize, m: &ModelInfo, chosen: bool, p: Palette, cx: &App) -> Stateful<Div> {
    row()
        .id(("clippy-model-option", index))
        .w_full()
        .flex_shrink_0()
        .min_h(rem_px(40.))
        .px(px(10.))
        .py(px(5.))
        .gap(px(10.))
        .rounded(px(6.))
        .cursor_pointer()
        .tab_index(0)
        .hover(|d| d.bg(p.hover))
        .focus_visible(|d| d.bg(p.hover))
        .when(chosen, |d| d.bg(p.accent.opacity(0.13)))
        .child(
            col()
                .flex_1()
                .min_w_0()
                .gap(px(1.))
                .child(
                    div()
                        .truncate()
                        .text_size(rem_px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.text)
                        .child(m.name.clone()),
                )
                .when(m.name != m.id, |d| {
                    d.child(
                        div()
                            .truncate()
                            .font_family(mono_font(cx))
                            .text_size(rem_px(10.5))
                            .text_color(p.dim)
                            .child(m.id.clone()),
                    )
                }),
        )
        // The column keeps its width, so names do not move when the choice does.
        .child(div().w(px(14.)).flex_shrink_0().when(chosen, |d| {
            d.child(icon("check").size(px(14.)).text_color(p.accent))
        }))
}

fn note_row(p: Palette) -> Div {
    row()
        .w_full()
        .min_w_0()
        .flex_wrap()
        .px_4()
        .py(px(8.))
        .gap(px(7.))
        .border_b_1()
        .border_color(p.line.opacity(0.45))
        .text_size(rem_px(SECONDARY))
        .text_color(p.dim)
}

fn spinner_icon(p: Palette) -> AnyElement {
    crate::motion::spinner(
        icon("loader-circle").size(px(13.)).text_color(p.accent),
        Duration::from_millis(900),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn reply_limits_accept_only_what_a_provider_could_take() {
        assert_eq!(parse_temperature("", 2.), Some(None));
        assert_eq!(parse_temperature("0,7", 2.), Some(Some(0.7)));
        assert_eq!(parse_temperature("1.5", 1.), None);
        assert_eq!(parse_temperature("NaN", 2.), None);
        assert_eq!(parse_max_tokens(" 4096 "), Some(Some(4096)));
        assert_eq!(parse_max_tokens("0"), None);
    }
}
