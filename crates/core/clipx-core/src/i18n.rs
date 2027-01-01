use fluent_bundle::{FluentArgs, FluentResource, FluentValue, concurrent::FluentBundle};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU8, Ordering},
    },
};
use unic_langid::LanguageIdentifier;

pub const LANGUAGE_SYSTEM: &str = "system";

const EN_US_FTL: &str = include_str!("../../../../assets/locales/en-US/clipx.ftl");
const PT_BR_FTL: &str = include_str!("../../../../assets/locales/pt-BR/clipx.ftl");
const UK_UA_FTL: &str = include_str!("../../../../assets/locales/uk-UA/clipx.ftl");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Locale {
    EnUs = 0,
    PtBr = 1,
    UkUa = 2,
}

impl Locale {
    pub const ALL: &'static [Locale] = &[Locale::EnUs, Locale::PtBr, Locale::UkUa];

    pub fn code(self) -> &'static str {
        match self {
            Locale::EnUs => "en-US",
            Locale::PtBr => "pt-BR",
            Locale::UkUa => "uk-UA",
        }
    }

    /// Native display name of the language (always shown in its own language).
    pub fn native_name(self) -> &'static str {
        match self {
            Locale::EnUs => "English (United States)",
            Locale::PtBr => "Português (Brasil)",
            Locale::UkUa => "Українська",
        }
    }

    pub fn from_code(code: &str) -> Option<Locale> {
        let normalized = code.trim().replace('_', "-").to_ascii_lowercase();
        if normalized.starts_with("uk") {
            Some(Locale::UkUa)
        } else if normalized.starts_with("pt-br") || normalized == "pt" {
            Some(Locale::PtBr)
        } else if normalized.starts_with("en") {
            Some(Locale::EnUs)
        } else {
            None
        }
    }

    fn from_u8(v: u8) -> Locale {
        match v {
            1 => Locale::PtBr,
            2 => Locale::UkUa,
            _ => Locale::EnUs,
        }
    }

    fn ftl_source(self) -> &'static str {
        match self {
            Locale::EnUs => EN_US_FTL,
            Locale::PtBr => PT_BR_FTL,
            Locale::UkUa => UK_UA_FTL,
        }
    }
}

/// Detects the operating system locale and maps it to a supported ClipX `Locale`.
/// Falls back to `Locale::EnUs` when unsupported or unavailable.
pub fn detect_system_locale() -> Locale {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"] {
        if let Ok(val) = std::env::var(var) {
            let trimmed = val.trim();
            if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("c") || trimmed == "POSIX" {
                continue;
            }
            // Strip encoding/modifier suffixes like `.UTF-8` or `@euro` and take first entry in `LANGUAGE`.
            let first = trimmed.split(':').next().unwrap_or(trimmed);
            let base = first
                .split('.')
                .next()
                .unwrap_or(first)
                .split('@')
                .next()
                .unwrap_or(first);
            if let Some(locale) = Locale::from_code(base) {
                return locale;
            }
        }
    }
    Locale::EnUs
}

/// Resolves a persisted language preference (`"system"`, `"en-US"`, `"pt-BR"`, `"uk-UA"`) to a concrete `Locale`.
pub fn resolve_language_pref(pref: &str) -> Locale {
    if pref.trim().is_empty() || pref.eq_ignore_ascii_case(LANGUAGE_SYSTEM) {
        detect_system_locale()
    } else {
        Locale::from_code(pref).unwrap_or(Locale::EnUs)
    }
}

static ACTIVE_LOCALE: AtomicU8 = AtomicU8::new(0);
static BUNDLES: OnceLock<HashMap<Locale, FluentBundle<FluentResource>>> = OnceLock::new();
static LOGGED_MISSING: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();

fn build_bundle(locale: Locale) -> FluentBundle<FluentResource> {
    let langid: LanguageIdentifier = locale
        .code()
        .parse()
        .expect("built-in locale identifier must be valid");
    let mut bundle = FluentBundle::new_concurrent(vec![langid]);
    // Disable Unicode bidi isolation marks so GPUI monospace text renders cleanly without invisible FSI/PDI glyphs.
    bundle.set_use_isolating(false);
    let res =
        FluentResource::try_new(locale.ftl_source().to_owned()).unwrap_or_else(|(res, errs)| {
            eprintln!(
                "ClipX i18n: syntax warnings in {} ({} errors)",
                locale.code(),
                errs.len()
            );
            res
        });
    if let Err(errs) = bundle.add_resource(res) {
        eprintln!(
            "ClipX i18n: duplicate keys in {} ({} errors)",
            locale.code(),
            errs.len()
        );
    }
    bundle
}

fn bundles() -> &'static HashMap<Locale, FluentBundle<FluentResource>> {
    BUNDLES.get_or_init(|| {
        let mut map = HashMap::with_capacity(Locale::ALL.len());
        for &locale in Locale::ALL {
            map.insert(locale, build_bundle(locale));
        }
        map
    })
}

fn log_missing_once(locale: Locale, key: &str) {
    let set = LOGGED_MISSING.get_or_init(|| Mutex::new(HashSet::new()));
    if let Ok(mut guard) = set.lock() {
        let token = format!("{}:{key}", locale.code());
        if guard.insert(token) {
            eprintln!(
                "ClipX i18n: missing translation key `{key}` for {}",
                locale.code()
            );
        }
    }
}

/// Returns the currently active `Locale` (lock-free).
pub fn current_locale() -> Locale {
    Locale::from_u8(ACTIVE_LOCALE.load(Ordering::Relaxed))
}

/// Sets the active locale directly.
pub fn set_locale(locale: Locale) {
    ACTIVE_LOCALE.store(locale as u8, Ordering::Relaxed);
}

/// Applies a language preference and returns the resolved `Locale`.
/// Supported values are `"system"`, `"en-US"`, `"pt-BR"` and `"uk-UA"`.
pub fn set_language_pref(pref: &str) -> Locale {
    let locale = resolve_language_pref(pref);
    set_locale(locale);
    locale
}

/// Argument value for Fluent message interpolation.
pub enum ArgValue<'a> {
    Str(Cow<'a, str>),
    Int(i64),
    Float(f64),
}

impl<'a> From<&'a str> for ArgValue<'a> {
    fn from(s: &'a str) -> Self {
        Self::Str(Cow::Borrowed(s))
    }
}
impl From<String> for ArgValue<'static> {
    fn from(s: String) -> Self {
        Self::Str(Cow::Owned(s))
    }
}
impl From<usize> for ArgValue<'static> {
    fn from(n: usize) -> Self {
        Self::Int(n as i64)
    }
}
impl From<u64> for ArgValue<'static> {
    fn from(n: u64) -> Self {
        Self::Int(n as i64)
    }
}
impl From<u32> for ArgValue<'static> {
    fn from(n: u32) -> Self {
        Self::Int(n as i64)
    }
}
impl From<i64> for ArgValue<'static> {
    fn from(n: i64) -> Self {
        Self::Int(n)
    }
}
impl From<f64> for ArgValue<'static> {
    fn from(n: f64) -> Self {
        Self::Float(n)
    }
}

fn format_in_locale(locale: Locale, key: &str, args: Option<&FluentArgs<'_>>) -> Option<String> {
    let bundle = bundles().get(&locale)?;
    let msg = bundle.get_message(key)?;
    let pattern = msg.value()?;
    let mut errors = Vec::new();
    let value = bundle.format_pattern(pattern, args, &mut errors);
    if !errors.is_empty() {
        log_missing_once(locale, key);
    }
    Some(value.into_owned())
}

/// Translates `key` in a specific locale (no fallback); used to index both languages.
pub fn t_in(locale: Locale, key: &str) -> String {
    format_in_locale(locale, key, None).unwrap_or_default()
}

/// Translates `key` in the active locale, falling back to `en-US` if missing.
pub fn t(key: &str) -> String {
    let locale = current_locale();
    if let Some(s) = format_in_locale(locale, key, None) {
        return s;
    }
    log_missing_once(locale, key);
    if locale != Locale::EnUs
        && let Some(s) = format_in_locale(Locale::EnUs, key, None)
    {
        return s;
    }
    String::new()
}

/// Translates `key` with named Fluent arguments, falling back to `en-US` if missing.
pub fn t_args(key: &str, pairs: &[(&str, ArgValue<'_>)]) -> String {
    let mut args = FluentArgs::with_capacity(pairs.len());
    for (name, val) in pairs {
        let fv = match val {
            ArgValue::Str(s) => FluentValue::from(s.as_ref()),
            ArgValue::Int(n) => FluentValue::from(*n),
            ArgValue::Float(f) => FluentValue::from(*f),
        };
        args.set(*name, fv);
    }
    let locale = current_locale();
    if let Some(s) = format_in_locale(locale, key, Some(&args)) {
        return s;
    }
    log_missing_once(locale, key);
    if locale != Locale::EnUs
        && let Some(s) = format_in_locale(Locale::EnUs, key, Some(&args))
    {
        return s;
    }
    String::new()
}

// ---------------------------------------------------------------------------
// Locale-aware number, date, and unit formatting (presentation only)
// ---------------------------------------------------------------------------

/// Formats an integer with locale-appropriate thousands separators.
pub fn fmt_integer(value: u64) -> String {
    fmt_integer_for(current_locale(), value)
}

pub fn fmt_integer_for(locale: Locale, value: u64) -> String {
    let sep = match locale {
        Locale::EnUs => ',',
        Locale::PtBr => '.',
        Locale::UkUa => '\u{00a0}',
    };
    let s = value.to_string();
    let bytes = s.as_bytes();
    let len = bytes.len();
    if len <= 3 {
        return s;
    }
    let mut out = String::with_capacity(len + len / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(b as char);
    }
    out
}

/// Formats a floating-point number with locale-appropriate decimal separator (`12.5` vs `12,5`).
pub fn fmt_decimal(value: f64, decimals: usize) -> String {
    fmt_decimal_for(current_locale(), value, decimals)
}

pub fn fmt_decimal_for(locale: Locale, value: f64, decimals: usize) -> String {
    let raw = format!("{value:.decimals$}");
    match locale {
        Locale::EnUs => raw,
        Locale::PtBr | Locale::UkUa => raw.replace('.', ","),
    }
}

/// Parses a user-entered numeric string accepting the active locale's decimal separator
/// (and `.` as a universal fallback) into a canonical `f64`.
pub fn parse_localized_f64(input: &str) -> Option<f64> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized = match current_locale() {
        Locale::PtBr => {
            if trimmed.contains(',') {
                trimmed.replace('.', "").replace(',', ".")
            } else {
                trimmed.to_owned()
            }
        }
        Locale::UkUa => {
            if trimmed.contains(',') {
                trimmed
                    .replace(['.', '\u{00a0}', '\u{202f}', ' '], "")
                    .replace(',', ".")
            } else {
                trimmed.replace(['\u{00a0}', '\u{202f}', ' '], "")
            }
        }
        Locale::EnUs => trimmed.replace(',', ""),
    };
    normalized.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Formats a byte count using locale-aware decimals and standard binary units (`B`, `KiB`, `MiB`, `GiB`).
pub fn fmt_bytes(bytes: u64) -> String {
    fmt_bytes_for(current_locale(), bytes)
}

pub fn fmt_bytes_for(locale: Locale, bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{} GiB", fmt_decimal_for(locale, b / GIB, 2))
    } else if b >= MIB {
        format!("{} MiB", fmt_decimal_for(locale, b / MIB, 1))
    } else if b >= KIB {
        format!("{} KiB", fmt_decimal_for(locale, b / KIB, 1))
    } else {
        format!("{} B", fmt_integer_for(locale, bytes))
    }
}

/// Formats a transfer speed in bytes/sec (`12.5 MiB/s` vs `12,5 MiB/s`).
pub fn fmt_speed(bytes_per_sec: f64) -> String {
    fmt_speed_for(current_locale(), bytes_per_sec)
}

pub fn fmt_speed_for(locale: Locale, bytes_per_sec: f64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    if bytes_per_sec >= MIB {
        format!("{} MiB/s", fmt_decimal_for(locale, bytes_per_sec / MIB, 1))
    } else if bytes_per_sec >= KIB {
        format!("{} KiB/s", fmt_decimal_for(locale, bytes_per_sec / KIB, 0))
    } else {
        format!(
            "{} B/s",
            fmt_integer_for(locale, bytes_per_sec.max(0.0) as u64)
        )
    }
}

/// Formats a percentage (`42.5%` vs `42,5%`).
pub fn fmt_percent(pct: f32) -> String {
    fmt_percent_for(current_locale(), pct)
}

pub fn fmt_percent_for(locale: Locale, pct: f32) -> String {
    format!("{}%", fmt_decimal_for(locale, pct as f64, 1))
}

/// Formats a Unix timestamp (seconds) as a localized short date (`Dec 22, 2026` vs `22/12/2026`).
pub fn fmt_date_unix(ts: u64) -> String {
    fmt_date_unix_for(current_locale(), ts)
}

pub fn fmt_date_unix_for(locale: Locale, ts: u64) -> String {
    let (year, month, day) = civil_from_days((ts / 86_400) as i64);
    match locale {
        Locale::EnUs => {
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let m = MONTHS[(month.saturating_sub(1) as usize).min(11)];
            format!("{m} {day}, {year}")
        }
        Locale::PtBr => format!("{day:02}/{month:02}/{year:04}"),
        Locale::UkUa => format!("{day:02}.{month:02}.{year:04}"),
    }
}

/// Howard Hinnant's civil-from-days algorithm (UTC).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

#[cfg(test)]
pub(crate) static TEST_LOCALE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    fn extract_keys_and_vars(source: &str) -> (Vec<String>, HashMap<String, HashSet<String>>) {
        let mut keys = Vec::new();
        let mut vars: HashMap<String, HashSet<String>> = HashMap::new();
        let mut current_key: Option<String> = None;
        for line in source.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if !line.starts_with(' ') && !line.starts_with('\t') && line.contains('=') {
                if let Some((k, rest)) = line.split_once('=') {
                    let key = k.trim().to_owned();
                    keys.push(key.clone());
                    let entry = vars.entry(key.clone()).or_default();
                    collect_vars(rest, entry);
                    current_key = Some(key);
                }
            } else if let Some(ref key) = current_key {
                let entry = vars.entry(key.clone()).or_default();
                collect_vars(trimmed, entry);
            }
        }
        (keys, vars)
    }

    fn collect_vars(text: &str, out: &mut HashSet<String>) {
        let bytes = text.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'$' {
                let start = i + 1;
                let mut end = start;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric()
                        || bytes[end] == b'_'
                        || bytes[end] == b'-')
                {
                    end += 1;
                }
                if end > start {
                    out.insert(text[start..end].to_owned());
                }
                i = end;
            } else {
                i += 1;
            }
        }
    }

    #[test]
    fn all_locale_resources_parse_cleanly_without_duplicates() {
        for &locale in Locale::ALL {
            let parsed = FluentResource::try_new(locale.ftl_source().to_owned());
            assert!(
                parsed.is_ok(),
                "Fluent syntax error in {}: {:?}",
                locale.code(),
                parsed.err().map(|(_, e)| e)
            );
            let (keys, _) = extract_keys_and_vars(locale.ftl_source());
            let mut seen = HashSet::new();
            for k in &keys {
                assert!(
                    seen.insert(k.clone()),
                    "Duplicate Fluent key `{k}` in {}",
                    locale.code()
                );
            }
        }
    }

    #[test]
    fn all_non_english_locales_have_complete_key_and_variable_parity() {
        let (en_keys, en_vars) = extract_keys_and_vars(EN_US_FTL);
        for (locale, source) in [(Locale::PtBr, PT_BR_FTL), (Locale::UkUa, UK_UA_FTL)] {
            let (keys, vars) = extract_keys_and_vars(source);
            let en_set: HashSet<_> = en_keys.iter().collect();
            let locale_set: HashSet<_> = keys.iter().collect();
            let missing: Vec<_> = en_set.difference(&locale_set).collect();
            let extra: Vec<_> = locale_set.difference(&en_set).collect();
            assert!(
                missing.is_empty(),
                "Missing keys in {}: {missing:?}",
                locale.code()
            );
            assert!(
                extra.is_empty(),
                "Extra keys in {}: {extra:?}",
                locale.code()
            );
            for key in &en_keys {
                assert_eq!(
                    en_vars.get(key),
                    vars.get(key),
                    "Variable mismatch for key `{key}` in {}",
                    locale.code()
                );
            }
        }
    }

    #[test]
    fn pluralization_and_fallback_work_in_all_locales() {
        let _guard = super::TEST_LOCALE_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        set_locale(Locale::EnUs);
        assert_eq!(
            t_args("active-downloads", &[("count", 1usize.into())]),
            "1 active download"
        );
        assert_eq!(
            t_args("active-downloads", &[("count", 3usize.into())]),
            "3 active downloads"
        );
        assert_eq!(
            t_args("playlist-items-count", &[("count", 1usize.into())]),
            "1 item"
        );
        assert_eq!(
            t_args("playlist-items-count", &[("count", 2usize.into())]),
            "2 items"
        );

        set_locale(Locale::PtBr);
        assert_eq!(
            t_args("active-downloads", &[("count", 1usize.into())]),
            "1 download ativo"
        );
        assert_eq!(
            t_args("active-downloads", &[("count", 3usize.into())]),
            "3 downloads ativos"
        );
        assert_eq!(
            t_args("playlist-items-count", &[("count", 1usize.into())]),
            "1 item"
        );
        assert_eq!(
            t_args("playlist-items-count", &[("count", 2usize.into())]),
            "2 itens"
        );
        assert_eq!(t("nav-settings"), "Configurações");

        set_locale(Locale::UkUa);
        assert_eq!(t("nav-settings"), "Налаштування");
        assert_eq!(
            t_args("active-downloads", &[("count", 2usize.into())]),
            "2 активні завантаження"
        );
        for (count, expected) in [
            (1usize, "1 активне завантаження"),
            (2, "2 активні завантаження"),
            (4, "4 активні завантаження"),
            (5, "5 активних завантажень"),
            (11, "11 активних завантажень"),
            (21, "21 активне завантаження"),
            (22, "22 активні завантаження"),
            (25, "25 активних завантажень"),
        ] {
            assert_eq!(
                t_args("active-downloads", &[("count", count.into())]),
                expected
            );
        }
        for (count, expected) in [
            (1usize, "1 файл"),
            (2, "2 файли"),
            (5, "5 файлів"),
            (11, "11 файлів"),
            (21, "21 файл"),
            (22, "22 файли"),
            (25, "25 файлів"),
        ] {
            assert_eq!(
                t_args("tool-files-count", &[("count", count.into())]),
                expected
            );
        }
        for (count, expected) in [
            (
                1usize,
                "1 файл було пропущено — ClipX підтримує лише відео- та аудіофайли.",
            ),
            (
                2,
                "2 файли було пропущено — ClipX підтримує лише відео- та аудіофайли.",
            ),
            (
                5,
                "5 файлів було пропущено — ClipX підтримує лише відео- та аудіофайли.",
            ),
            (
                11,
                "11 файлів було пропущено — ClipX підтримує лише відео- та аудіофайли.",
            ),
            (
                21,
                "21 файл було пропущено — ClipX підтримує лише відео- та аудіофайли.",
            ),
        ] {
            assert_eq!(
                t_args("media-input-rejected-many", &[("count", count.into())]),
                expected
            );
        }
        for (count, expected) in [
            (1usize, "1 помилка"),
            (2, "2 помилки"),
            (5, "5 помилок"),
            (11, "11 помилок"),
            (21, "21 помилка"),
        ] {
            assert_eq!(
                t_args("tool-status-failed", &[("count", count.into())]),
                expected
            );
        }
        for (count, expected) in [
            (1usize, "1 дублікат"),
            (2, "2 дублікати"),
            (5, "5 дублікатів"),
            (11, "11 дублікатів"),
            (21, "21 дублікат"),
        ] {
            assert_eq!(
                t_args("batch-count-duplicate", &[("count", count.into())]),
                expected
            );
        }
        for (key, expected) in [
            ("search-downloads", "Пошук завантажень"),
            ("search-favorites", "Пошук в обраному"),
            ("search-history", "Пошук в історії"),
            ("search-terminal", "Пошук у терміналі"),
        ] {
            assert_eq!(t(key), expected);
        }
        assert_eq!(Locale::from_code("uk-UA"), Some(Locale::UkUa));
        assert_eq!(Locale::from_code("uk"), Some(Locale::UkUa));
        assert_eq!(resolve_language_pref("uk-UA"), Locale::UkUa);
    }

    #[test]
    fn number_and_date_formatting_respects_locale() {
        assert_eq!(fmt_integer_for(Locale::EnUs, 1024), "1,024");
        assert_eq!(fmt_integer_for(Locale::PtBr, 1024), "1.024");
        assert_eq!(fmt_integer_for(Locale::UkUa, 1024), "1\u{00a0}024");

        assert_eq!(
            fmt_speed_for(Locale::EnUs, 12.5 * 1024.0 * 1024.0),
            "12.5 MiB/s"
        );
        assert_eq!(
            fmt_speed_for(Locale::PtBr, 12.5 * 1024.0 * 1024.0),
            "12,5 MiB/s"
        );
        assert_eq!(
            fmt_speed_for(Locale::UkUa, 12.5 * 1024.0 * 1024.0),
            "12,5 MiB/s"
        );

        // 2026-12-22 00:00:00 UTC = 1797897600
        assert_eq!(
            fmt_date_unix_for(Locale::EnUs, 1_797_897_600),
            "Dec 22, 2026"
        );
        assert_eq!(fmt_date_unix_for(Locale::PtBr, 1_797_897_600), "22/12/2026");
        assert_eq!(fmt_date_unix_for(Locale::UkUa, 1_797_897_600), "22.12.2026");
    }

    #[test]
    fn localized_number_parsing_accepts_pt_br_and_en_us() {
        let _guard = super::TEST_LOCALE_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        set_locale(Locale::PtBr);
        assert_eq!(parse_localized_f64("12,5"), Some(12.5));
        assert_eq!(parse_localized_f64("12.5"), Some(12.5));
        set_locale(Locale::UkUa);
        assert_eq!(parse_localized_f64("12,5"), Some(12.5));
        assert_eq!(parse_localized_f64("1\u{00a0}234,5"), Some(1234.5));
        set_locale(Locale::EnUs);
        assert_eq!(parse_localized_f64("12.5"), Some(12.5));
    }
}
