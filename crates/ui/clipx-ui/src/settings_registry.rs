//! Single source of truth for searchable settings. Rows render their name and description
//! from here (by stable id), and the Settings search indexes exactly the same entries in
//! every locale, so the two can never drift apart.

use super::*;
use crate::settings_window::SettingsCategory as C;
use std::{cell::Cell, rc::Rc};

pub(crate) struct Entry {
    pub id: &'static str,
    pub category: C,
    label: &'static str,
    info: Option<&'static str>,
    /// Extra synonyms that appear in neither translation.
    keywords: &'static str,
}

macro_rules! entries {
    ($($category:ident { $($id:literal : $label:literal $(, $info:literal)? $(=> $kw:literal)? );+ $(;)? })+) => {
        pub(crate) const ENTRIES: &[Entry] = &[
            $($(Entry {
                id: $id,
                category: C::$category,
                label: $label,
                info: entries!(@opt $($info)?),
                keywords: entries!(@kw $($kw)?),
            },)+)+
        ];
    };
    (@opt) => { None };
    (@opt $v:literal) => { Some($v) };
    (@kw) => { "" };
    (@kw $v:literal) => { $v };
}

entries! {
    General {
        "language": "pref-language", "pref-language-info";
        "minimize": "pref-minimize", "pref-minimize-info" => "tray bandeja";
        "open-double-click": "pref-open-double-click", "pref-open-double-click-info";
        "open-enter": "pref-open-enter", "pref-open-enter-info";
    }
    ThemeSub {
        "theme": "pref-theme" => "dark light escuro claro";
        "accent-color": "pref-accent", "pref-accent-info" => "color cor hex";
        "reduce-motion": "pref-reduce-motion", "pref-reduce-motion-info" => "animation animação";
    }
    LayoutSub {
        "navigation-layout": "pref-navigation-layout", "pref-navigation-layout-info" => "sidebar toolbar barra lateral horizontal vertical";
        "show-menu-bar": "pref-show-menu-bar", "pref-show-menu-bar-info" => "menubar menu";
    }
    FontsSub {
        "primary-font": "pref-primary-font", "pref-primary-font-info" => "typography tipografia";
        "secondary-font": "pref-secondary-font", "pref-secondary-font-info" => "typography tipografia";
        "ui-font-size": "pref-ui-font-size", "pref-ui-font-size-info" => "typography tipografia zoom scale escala";
    }
    MetaSub {
        "meta-type-icons": "pref-meta-type-icons", "pref-meta-type-icons-info";
        "meta-show": "pref-meta-show";
        "meta-format": "pref-meta-format";
        "meta-resolution": "pref-meta-resolution";
        "meta-fps": "pref-meta-fps";
        "meta-codecs": "pref-meta-codecs";
        "meta-bitrate": "pref-meta-bitrate";
        "meta-size": "pref-meta-size";
        "meta-duration": "pref-meta-duration";
        "meta-author": "pref-meta-author";
        "meta-platform": "pref-meta-platform";
        "meta-date": "pref-meta-date";
    }
    StatusBarSub {
        "sb-show-bar": "pref-sb-show";
        "sb-sidebar": "pref-sb-sidebar";
        "sb-status": "pref-sb-status";
        "sb-speed": "pref-sb-speed";
        "sb-update": "pref-sb-update";
        "reset-statusbar": "pref-sb-reset", "pref-sb-reset-desc";
    }
    Notifications {
        "notif-enabled": "pref-notif-enabled", "pref-notif-enabled-info";
        "notif-downloads": "pref-notif-downloads", "pref-notif-downloads-info";
        "notif-conversions": "pref-notif-conversions", "pref-notif-conversions-info";
        "notif-compressions": "pref-notif-compressions", "pref-notif-compressions-info";
        "notif-errors": "pref-notif-errors", "pref-notif-errors-info";
        "notif-when-focused": "pref-notif-when-focused", "pref-notif-when-focused-info";
    }
    DownloadsGeneralSub {
        "new-download-behavior": "pref-new-download-behavior", "pref-new-download-behavior-desc";
        "auto-paste-links": "pref-auto-paste-links", "pref-auto-paste-links-info" => "clipboard";
        "folder": "pref-folder", "pref-folder-info" => "directory diretório destino";
        "limit": "pref-limit", "pref-limit-info";
        "organize-by-type": "pref-organize-by-type", "pref-organize-by-type-info";
        "auto-retry": "pref-auto-retry", "pref-auto-retry-info";
        "max-auto-retries": "pref-max-auto-retries", "pref-max-auto-retries-info";
    }
    DownloadsProfilesSub {
        "active-profile": "profile-active", "profile-active-desc" => "smart download";
        "manage-profiles": "profile-manage", "profile-manage-desc";
    }
    DownloadsMediaSub {
        "profile-media-type": "profile-media-type";
        "profile-format": "profile-output-format";
        "profile-res": "profile-max-resolution";
        "profile-fps": "profile-fps";
        "profile-vcodec": "profile-video-codec";
        "profile-acodec": "profile-audio-codec";
        "profile-bitrate": "profile-audio-bitrate";
        "profile-aquality": "profile-audio-quality";
    }
    DownloadsMetadataSub {
        "profile-embed-meta": "profile-embed-metadata";
        "profile-embed-thumb": "profile-embed-thumbnail";
        "profile-embed-chapters": "profile-embed-chapters";
        "profile-dl-subs": "profile-download-subs";
        "profile-embed-subs": "profile-embed-subs";
        "profile-sub-lang": "profile-sub-lang";
    }
    DownloadsFileSub {
        "profile-save-to": "profile-save-to";
        "profile-custom-folder": "profile-custom-folder";
        "profile-organize": "profile-organize-by-type";
        "profile-template": "profile-filename-template";
        "profile-dup": "profile-duplicate-behavior";
    }
    DownloadsBehaviorSub {
        "profile-priority": "profile-priority";
        "profile-fallback": "profile-quality-fallback";
        "profile-playlist": "profile-playlist-behavior";
    }
    StorageDiskSpaceSub {
        "storage-disk": "settings-sub-storage-disk" => "free space espaço livre drive";
    }
    StorageUsageSub {
        "storage-usage": "settings-sub-storage-usage", "storage-usage-note" => "cache temp";
    }
    Network {
        "limit-speed": "pref-limit-speed", "pref-limit-speed-info";
        "speed-limit": "pref-speed-limit", "pref-limit-speed-info";
        "concurrent-fragments": "pref-concurrent-fragments", "pref-concurrent-fragments-info";
        "timeout": "pref-timeout", "pref-timeout-info";
        "retries": "pref-retries";
        "fragment-retries": "pref-fragment-retries";
        "proxy": "pref-proxy", "pref-proxy-info";
    }
    Clippy {
        "clippy-enabled": "pref-clippy-enabled", "pref-clippy-enabled-info" => "ai ia assistant assistente";
        "clippy-confirm": "pref-clippy-confirm", "pref-clippy-confirm-info" => "ai ia actions ações";
        "clippy-separate-window": "pref-clippy-separate-window", "pref-clippy-separate-window-info" => "window janela pop out";
        "clippy-provider": "pref-clippy-provider", "pref-clippy-provider-info" => "openai anthropic claude gemini google ollama";
        "clippy-base-url": "pref-clippy-base-url", "pref-clippy-base-url-info" => "endpoint url ollama";
        "clippy-api-key": "pref-clippy-api-key", "pref-clippy-api-key-info" => "api key chave credential";
        "clippy-model": "pref-clippy-model", "pref-clippy-model-info" => "model modelo llm";
        "clippy-test": "pref-clippy-test", "pref-clippy-test-info" => "connection conexão";
        "clippy-temperature": "pref-clippy-temperature", "pref-clippy-temperature-info";
        "clippy-max-tokens": "pref-clippy-max-tokens", "pref-clippy-max-tokens-info";
        "clippy-instructions": "pref-clippy-instructions", "pref-clippy-instructions-info" => "system prompt";
    }
    ApiServer {
        "api-enabled": "pref-api-enabled", "pref-api-enabled-info" => "rest http swagger openapi";
        "api-port": "pref-api-port", "pref-api-port-info" => "rest http localhost";
        "api-status": "pref-api-status" => "rest server servidor";
        "api-token": "pref-api-token", "pref-api-token-info" => "bearer auth";
        "api-folders": "pref-api-folders", "pref-api-folders-info" => "media pasta folder path";
        "api-swagger": "pref-api-swagger", "pref-api-swagger-info" => "openapi docs";
    }
    BehaviorSub {
        "resume": "pref-resume";
        "keep-partial": "pref-keep-partial";
        "restrict-filenames": "pref-restrict-filenames";
        "embed-metadata": "pref-embed-metadata";
        "embed-thumbnail": "pref-embed-thumbnail";
        "embed-subtitles": "pref-embed-subtitles";
        "write-description": "pref-write-description";
        "write-info-json": "pref-write-info-json";
    }
    PostProcSub {
        "keep-original": "pref-keep-original";
        "audio-quality": "pref-audio-quality";
        "audio-codec": "pref-audio-codec";
        "ffmpeg-threads": "pref-ffmpeg-threads";
    }
    ToolsGeneralSub {
        "tools-converter-enabled": "settings-tools-converter-enabled", "settings-tools-converter-enabled-desc";
        "tools-compressor-enabled": "settings-tools-compressor-enabled", "settings-tools-compressor-enabled-desc";
        "tools-trimmer-enabled": "settings-tools-trimmer-enabled", "settings-tools-trimmer-enabled-desc";
        "tools-terminal-enabled": "settings-tools-terminal-enabled", "settings-tools-terminal-enabled-desc";
        "tools-accel": "settings-tools-accel", "settings-tools-accel-desc" => "gpu hardware";
        "tools-max-concurrent": "settings-tools-max-concurrent", "settings-tools-max-concurrent-desc";
    }
    ToolsConverterSub {
        "tools-output-dir": "settings-tools-output-dir", "settings-tools-output-dir-desc";
    }
    ToolsCompressorSub {
        "tools-cmp-output-dir": "settings-tools-cmp-output-dir", "settings-tools-cmp-output-dir-desc";
    }
    ToolsTerminalSub {
        "term-autoscroll": "pref-terminal-autoscroll";
        "term-wordwrap": "pref-terminal-wordwrap";
        "term-scrollback": "pref-terminal-scrollback";
        "term-preserve": "pref-terminal-preserve";
        "term-font-size": "pref-terminal-font-size";
        "verbose-logging": "pref-verbose", "pref-verbose-info";
    }
    ToolsDiagnosticsSub {
        "binaries": "pref-folder" => "bin";
        "ytdlp-path": "pref-ytdlp-path" => "yt-dlp";
        "ffmpeg-path": "pref-ffmpeg-path";
        "ffprobe-path": "pref-ffprobe-path";
    }
    AboutUpdatesSub {
        "auto-check-updates": "pref-auto-check-updates", "pref-auto-check-updates-info";
        "auto-download-updates": "pref-auto-download-updates", "pref-auto-download-updates-info";
        "auto-install-updates": "pref-auto-install-updates", "pref-auto-install-updates-info";
        "current-version": "pref-current-version";
        "release-channel": "pref-release-channel";
        "check-updates": "pref-check-app-updates", "pref-check-updates-info";
        "last-checked": "pref-last-checked";
        "preview-update-dialog": "pref-preview-update-dialog", "pref-preview-update-dialog-info";
    }
}

pub(crate) fn entry(id: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.id == id)
}

/// Localized name of a registered setting.
pub(crate) fn label(id: &str) -> String {
    entry(id).map(|e| i18n::t(e.label)).unwrap_or_default()
}

/// Localized description of a registered setting, when it has a static one.
pub(crate) fn info(id: &str) -> Option<String> {
    entry(id).and_then(|e| e.info).map(i18n::t)
}

impl Entry {
    pub(crate) fn label(&self) -> String {
        i18n::t(self.label)
    }

    pub(crate) fn info(&self) -> Option<String> {
        self.info.map(i18n::t)
    }

    /// `Category → Subcategory` in the active locale.
    pub(crate) fn path(&self) -> String {
        let leaf = self.category.label();
        match self.category.parent() {
            Some(parent) => format!("{} → {leaf}", parent.label()),
            None => leaf,
        }
    }

    fn haystack(&self) -> String {
        let mut text = String::from(self.keywords);
        let categories = [Some(self.category), self.category.parent()];
        for &locale in i18n::Locale::ALL {
            let keys = [Some(self.label), self.info]
                .into_iter()
                .chain(categories.map(|c| c.map(C::label_key)));
            for key in keys.flatten() {
                text.push(' ');
                text.push_str(&i18n::t_in(locale, key));
            }
        }
        text.push(' ');
        text.push_str(self.id);
        fold(&text)
    }
}

/// Lowercases and strips Portuguese diacritics so "configuracao" matches "configuração".
fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'ê' | 'è' | 'ë' => 'e',
            'í' | 'î' | 'ì' | 'ï' => 'i',
            'ó' | 'ô' | 'õ' | 'ò' | 'ö' => 'o',
            'ú' | 'û' | 'ù' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// Settings matching every word of `query`, name matches first.
pub(crate) fn search(query: &str) -> Vec<&'static Entry> {
    let query = fold(query);
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<_> = ENTRIES
        .iter()
        // The update-dialog preview row only exists in debug builds.
        .filter(|e| cfg!(debug_assertions) || e.id != "preview-update-dialog")
        .filter(|e| {
            let text = e.haystack();
            words.iter().all(|w| text.contains(w))
        })
        .collect();
    hits.sort_by_key(|e| {
        let name = fold(&e.label());
        !words.iter().all(|w| name.contains(w))
    });
    hits
}

/// The setting currently being revealed after a search result was chosen.
pub(crate) struct Highlight {
    pub id: &'static str,
    pub generation: u64,
    /// Set until the target row has reported its position and been scrolled into view.
    pub pending_scroll: Rc<Cell<bool>>,
    pub scroll: ScrollHandle,
}

impl Global for Highlight {}

pub(crate) const HIGHLIGHT_DURATION: Duration = Duration::from_millis(1800);

/// Marks `row` as the search target when `id` matches: tints it temporarily (static under
/// Reduce Motion) and scrolls the Settings pane to it.
pub(crate) fn highlight_row(row: Div, id: &str, p: Palette, cx: &App) -> Div {
    let Some(h) = cx.try_global::<Highlight>() else {
        return row;
    };
    // Profile editor rows are shared with the Profiles window; only Settings uses `sd-`.
    let matches = h.id == id
        || id
            .strip_prefix("sd-")
            .is_some_and(|rest| h.id.strip_prefix("profile-") == Some(rest));
    if !matches {
        return row;
    }
    let reduce = cx.global::<AppController>().prefs.reduce;
    let pending = h.pending_scroll.clone();
    let scroll = h.scroll.clone();
    let tint = div()
        .absolute()
        .inset_0()
        .bg(p.accent.opacity(0.16))
        .border_l_2()
        .border_color(p.accent);
    let tint = if reduce {
        tint.into_any_element()
    } else {
        tint.with_animation(
            ("setting-highlight", h.generation as usize),
            Animation::new(HIGHLIGHT_DURATION),
            |d, t| d.opacity(((1.0 - t) / 0.4).min(1.0)),
        )
        .into_any_element()
    };
    row.relative().child(tint).child(
        canvas(
            move |bounds, w, _| {
                if !pending.replace(false) {
                    return;
                }
                let viewport = scroll.bounds();
                let max = scroll.max_offset().y.max(px(0.));
                let mut offset = scroll.offset();
                offset.y =
                    (offset.y - (bounds.top() - viewport.top() - px(72.))).clamp(-max, px(0.));
                scroll.set_offset(offset);
                w.refresh();
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn registry_ids_are_unique_and_keys_exist_in_every_locale() {
        let mut ids = HashSet::new();
        for e in ENTRIES {
            assert!(ids.insert(e.id), "duplicate id {}", e.id);
            for &locale in i18n::Locale::ALL {
                for key in [Some(e.label), e.info].into_iter().flatten() {
                    assert!(!i18n::t_in(locale, key).is_empty(), "missing {key}");
                }
            }
        }
    }

    #[::core::prelude::v1::test]
    fn search_matches_both_languages_without_accents() {
        for query in ["ui font size", "tamanho da fonte", "tipografia"] {
            assert!(
                search(query).iter().any(|e| e.id == "ui-font-size"),
                "{query}"
            );
        }
        assert!(search("   ").is_empty());
    }
}
