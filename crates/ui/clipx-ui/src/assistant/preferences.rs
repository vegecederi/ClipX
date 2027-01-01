//! What can be chosen for the current conversation. Providers, keys and models stay in
//! Settings.

use super::*;
use crate::{panel::settings_group, widgets::droplist_settings};
use clipx_ai::history::{ChatPrefs, LANGUAGES, ResponseStyle};
use gpui_component::switch::Switch;

const STYLES: [(ResponseStyle, &str); 3] = [
    (ResponseStyle::Concise, "assistant-style-concise"),
    (ResponseStyle::Balanced, "assistant-style-balanced"),
    (ResponseStyle::Detailed, "assistant-style-detailed"),
];

impl AssistantPanel {
    fn set_prefs(&mut self, change: impl FnOnce(&mut ChatPrefs), cx: &mut Context<Self>) {
        change(&mut self.conversations[self.current].prefs);
        self.save(self.current);
        cx.notify();
    }

    pub(super) fn preferences(&self, p: Palette, cx: &Context<Self>) -> Div {
        let conversation = &self.conversations[self.current];
        let prefs = &conversation.prefs;
        // A reply under way was asked with the preferences it started with.
        let locked = self.reply_of(conversation.id).is_some();
        let unset = || i18n::t("assistant-setting-none");

        let style = STYLES.iter().position(|(s, _)| *s == prefs.style);
        let styles = droplist_settings(
            "assistant-pref-style",
            i18n::t(STYLES[style.unwrap_or(1)].1),
            STYLES.iter().map(|(_, key)| i18n::t(key)).collect(),
            style,
            false,
            locked,
            px(200.),
            p,
            cx,
            |s: &mut Self, index, _, cx| {
                if let Some((style, _)) = STYLES.get(index) {
                    s.set_prefs(|prefs| prefs.style = *style, cx);
                }
            },
        );
        // Position 0 is "automatic".
        let language = prefs
            .language
            .as_deref()
            .and_then(|code| LANGUAGES.iter().position(|(c, ..)| *c == code))
            .map_or(0, |at| at + 1);
        let mut names = vec![i18n::t("assistant-language-auto")];
        names.extend(LANGUAGES.iter().map(|(_, name, _)| name.to_string()));
        let languages = droplist_settings(
            "assistant-pref-language",
            names[language].clone(),
            names.clone(),
            Some(language),
            false,
            locked,
            px(260.),
            p,
            cx,
            |s: &mut Self, index, _, cx| {
                let code = index
                    .checked_sub(1)
                    .and_then(|i| LANGUAGES.get(i))
                    .map(|(code, ..)| code.to_string());
                s.set_prefs(|prefs| prefs.language = code, cx);
            },
        );

        let switch = |id: &'static str,
                      label: &str,
                      value: bool,
                      disabled: bool,
                      apply: fn(&mut ChatPrefs, bool)| {
            Switch::new(id)
                .checked(value)
                .color(p.accent)
                .disabled(disabled)
                .accessibility_label(i18n::t(label))
                .tab_stop(true)
                .on_change(cx.listener(move |s, value: &bool, _, cx| {
                    let value = *value;
                    s.set_prefs(|prefs| apply(prefs, value), cx);
                }))
                .into_any_element()
        };
        // Temporary can only be chosen before anything was saved.
        let started = !conversation.turns.is_empty() && !prefs.temporary;
        let confirms_globally = self.config.settings.confirm_actions;

        let provider = self
            .config
            .settings
            .provider
            .map(|provider| provider.name().to_string())
            .unwrap_or_else(unset);
        let model = Some(self.config.settings.model())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(unset);
        let group = |title: &str, body: Div| settings_group(i18n::t(title), body, None, p, cx);

        col()
            .w_full()
            .pb(px(GUTTER))
            .gap(px(GAP))
            .child(group(
                "assistant-group-model",
                col()
                    .child(fact("assistant-setting-provider", provider, p))
                    .child(fact("assistant-setting-model", model, p)),
            ))
            .child(group(
                "assistant-group-conversation",
                col()
                    .child(option("assistant-style", None, styles, p))
                    .child(option("assistant-language", None, languages, p))
                    .child(option(
                        "assistant-temporary",
                        Some(if started {
                            "assistant-temporary-started"
                        } else {
                            "assistant-temporary-hint"
                        }),
                        switch(
                            "assistant-pref-temporary",
                            "assistant-temporary",
                            prefs.temporary,
                            locked || started,
                            |prefs, v| prefs.temporary = v,
                        ),
                        p,
                    ))
                    .child(option(
                        "assistant-tools",
                        Some("assistant-tools-hint"),
                        switch(
                            "assistant-pref-tools",
                            "assistant-tools",
                            prefs.tools,
                            locked,
                            |prefs, v| prefs.tools = v,
                        ),
                        p,
                    ))
                    .child(option(
                        "assistant-confirm",
                        Some(if confirms_globally {
                            "assistant-confirm-global"
                        } else {
                            "assistant-confirm-hint"
                        }),
                        switch(
                            "assistant-pref-confirm",
                            "assistant-confirm",
                            confirms_globally || prefs.confirm,
                            locked || confirms_globally,
                            |prefs, v| prefs.confirm = v,
                        ),
                        p,
                    )),
            ))
            .child(group("assistant-group-context", self.context_usage(p)))
            .child(
                row()
                    .w_full()
                    .flex_wrap()
                    .pt(px(GAP))
                    .gap(px(GAP))
                    .child(
                        crate::widgets::settings_button("assistant-restore", p, cx)
                            .rounded(px(PILL))
                            .label(i18n::t("assistant-restore"))
                            .disabled(locked || *prefs == ChatPrefs::default())
                            .on_click(cx.listener(|s, _, _, cx| {
                                // A temporary chat under way stays unsaved.
                                let current = &s.conversations[s.current];
                                let temporary =
                                    current.prefs.temporary && !current.turns.is_empty();
                                s.set_prefs(
                                    |prefs| {
                                        *prefs = ChatPrefs {
                                            temporary,
                                            ..Default::default()
                                        }
                                    },
                                    cx,
                                );
                            })),
                    )
                    .child(open_settings_button("assistant-manage", false, p, cx)),
            )
    }

    fn context_usage(&self, p: Palette) -> Div {
        // A count made by another model says nothing about this one.
        let used = self.conversations[self.current]
            .context
            .as_ref()
            .filter(|c| c.model == self.config.settings.model())
            .map(|c| c.tokens);
        let body = col().w_full().px(px(PAD)).py(px(10.)).gap(px(GAP));
        let text = |content: String| {
            div()
                .w_full()
                .whitespace_normal()
                .text_size(rem_px(SECONDARY))
                .text_color(p.dim)
                .child(content)
        };
        match (used, self.config.context_window.filter(|w| *w > 0)) {
            (Some(used), Some(window)) => {
                let fraction = (used as f32 / window as f32).min(1.);
                body.child(clipx_progress_bar(Some(fraction), p))
                    .child(text(i18n::t_args(
                        "assistant-context-used",
                        &[
                            ("used", used.to_string().into()),
                            ("window", window.to_string().into()),
                            ("percent", format!("{:.0}", fraction * 100.).into()),
                        ],
                    )))
            }
            (Some(used), None) => body.child(text(i18n::t_args(
                "assistant-context-tokens",
                &[("used", used.to_string().into())],
            ))),
            (None, _) => body.child(text(i18n::t("assistant-context-unknown"))),
        }
    }
}

/// A line of a settings group that only states something.
fn fact(label: &str, value: String, p: Palette) -> Div {
    line(p)
        .child(div().flex_shrink_0().child(i18n::t(label)))
        .child(div().min_w_0().truncate().text_color(p.dim).child(value))
}

/// A line of a settings group with its control at the end.
fn option(label: &str, hint: Option<&str>, control: AnyElement, p: Palette) -> Div {
    line(p)
        .child(
            col()
                .flex_1()
                .gap(px(2.))
                .child(div().whitespace_normal().child(i18n::t(label)))
                .when_some(hint, |d, hint| {
                    d.child(
                        div()
                            .whitespace_normal()
                            .text_size(rem_px(11.))
                            .text_color(p.dim)
                            .child(i18n::t(hint)),
                    )
                }),
        )
        .child(div().flex_shrink_0().child(control))
}

fn line(p: Palette) -> Div {
    row()
        .w_full()
        .flex_wrap()
        .justify_between()
        .gap(px(PAD))
        .px(px(PAD))
        .py(px(10.))
        .border_b_1()
        .border_color(p.line.opacity(0.45))
}
