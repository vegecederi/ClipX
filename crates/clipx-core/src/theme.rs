//! Centralized, strongly-typed theme engine specification for ClipX.
//!
//! Defines built-in theme identifiers, semantic color palettes, legacy preference
//! migration, and contrast/color helpers without depending on any UI framework.
//! Built-in third-party palettes follow their upstream official specifications
//! (MIT License):
//! - Catppuccin (Latte, Mocha): https://github.com/catppuccin/catppuccin
//! - Nord: https://github.com/nordtheme/nord
//! - Gruvbox (Dark, Light): https://github.com/morhetz/gruvbox
//! - Tokyo Night: https://github.com/enkia/tokyo-night-vscode-theme

use serde::{Deserialize, Serialize};

/// Persisted preference value that follows the operating system's light/dark mode.
pub const THEME_SYSTEM: &str = "system";

/// Light or Dark classification for a resolved theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemeAppearance {
    Light,
    Dark,
}

impl ThemeAppearance {
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

/// Stable identifier for every built-in ClipX theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemeId {
    DefaultDark,
    DefaultLight,
    CatppuccinLatte,
    CatppuccinMocha,
    Nord,
    GruvboxDark,
    GruvboxLight,
    TokyoNight,
}

impl ThemeId {
    /// Ordered list of all built-in themes for selectors and iteration.
    pub const ALL: [Self; 8] = [
        Self::DefaultDark,
        Self::DefaultLight,
        Self::CatppuccinLatte,
        Self::CatppuccinMocha,
        Self::Nord,
        Self::GruvboxDark,
        Self::GruvboxLight,
        Self::TokyoNight,
    ];

    /// Stable kebab-case identifier persisted in `settings.toml`.
    pub const fn id(self) -> &'static str {
        match self {
            Self::DefaultDark => "default-dark",
            Self::DefaultLight => "default-light",
            Self::CatppuccinLatte => "catppuccin-latte",
            Self::CatppuccinMocha => "catppuccin-mocha",
            Self::Nord => "nord",
            Self::GruvboxDark => "gruvbox-dark",
            Self::GruvboxLight => "gruvbox-light",
            Self::TokyoNight => "tokyo-night",
        }
    }

    /// Official display name of the theme.
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::DefaultDark => "Default Dark",
            Self::DefaultLight => "Default Light",
            Self::CatppuccinLatte => "Catppuccin Latte",
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::Nord => "Nord",
            Self::GruvboxDark => "Gruvbox Dark",
            Self::GruvboxLight => "Gruvbox Light",
            Self::TokyoNight => "Tokyo Night",
        }
    }

    pub const fn appearance(self) -> ThemeAppearance {
        match self {
            Self::DefaultLight | Self::CatppuccinLatte | Self::GruvboxLight => {
                ThemeAppearance::Light
            }
            Self::DefaultDark
            | Self::CatppuccinMocha
            | Self::Nord
            | Self::GruvboxDark
            | Self::TokyoNight => ThemeAppearance::Dark,
        }
    }

    pub const fn is_dark(self) -> bool {
        self.appearance().is_dark()
    }

    /// Parses a canonical or legacy stored theme identifier.
    pub fn from_stored(raw: &str) -> Option<Self> {
        let key = raw.trim().to_ascii_lowercase();
        match key.as_str() {
            "default-dark" | "dark" => Some(Self::DefaultDark),
            "default-light" | "light" => Some(Self::DefaultLight),
            "catppuccin-latte" => Some(Self::CatppuccinLatte),
            "catppuccin-mocha" => Some(Self::CatppuccinMocha),
            "nord" => Some(Self::Nord),
            "gruvbox-dark" => Some(Self::GruvboxDark),
            "gruvbox-light" => Some(Self::GruvboxLight),
            "tokyo-night" => Some(Self::TokyoNight),
            _ => None,
        }
    }

    /// Returns the full specification (metadata + semantic palette) for this theme.
    pub const fn spec(self) -> &'static ThemeSpec {
        match self {
            Self::DefaultDark => &THEME_DEFAULT_DARK,
            Self::DefaultLight => &THEME_DEFAULT_LIGHT,
            Self::CatppuccinLatte => &THEME_CATPPUCCIN_LATTE,
            Self::CatppuccinMocha => &THEME_CATPPUCCIN_MOCHA,
            Self::Nord => &THEME_NORD,
            Self::GruvboxDark => &THEME_GRUVBOX_DARK,
            Self::GruvboxLight => &THEME_GRUVBOX_LIGHT,
            Self::TokyoNight => &THEME_TOKYO_NIGHT,
        }
    }

    /// Default `#RRGGBB` accent color string for this theme.
    pub fn default_accent_hex(self) -> &'static str {
        match self {
            Self::DefaultDark => "#AAC4FF",
            Self::DefaultLight => "#355ECE",
            Self::CatppuccinLatte => "#1E66F5",
            Self::CatppuccinMocha => "#89B4FA",
            Self::Nord => "#88C0D0",
            Self::GruvboxDark => "#FABD2F",
            Self::GruvboxLight => "#076678",
            Self::TokyoNight => "#7AA2F7",
        }
    }
}

/// User theme preference persisted in `Settings::theme`.
/// Supports built-in themes and following the OS appearance (`System`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemePreference {
    System,
    Theme(ThemeId),
}

impl ThemePreference {
    /// Parses a canonical or legacy preference string, safely falling back to `DefaultDark`.
    pub fn parse(raw: &str) -> Self {
        let key = raw.trim().to_ascii_lowercase();
        if key == THEME_SYSTEM || key == "automatic" || key == "auto" {
            return Self::System;
        }
        Self::Theme(ThemeId::from_stored(&key).unwrap_or(ThemeId::DefaultDark))
    }

    /// Canonical string value persisted to `settings.toml`.
    pub const fn as_stored(self) -> &'static str {
        match self {
            Self::System => THEME_SYSTEM,
            Self::Theme(id) => id.id(),
        }
    }

    /// Resolves this preference into a concrete `ThemeId` given the OS dark-mode flag.
    pub const fn resolve(self, system_is_dark: bool) -> ThemeId {
        match self {
            Self::System => {
                if system_is_dark {
                    ThemeId::DefaultDark
                } else {
                    ThemeId::DefaultLight
                }
            }
            Self::Theme(id) => id,
        }
    }
}

/// Semantic RGB color specification (`0xRRGGBB`) for a ClipX theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemePaletteSpec {
    // Surfaces
    pub bg: u32,
    pub rail: u32,
    pub console_bg: u32,
    pub elevated: u32,
    pub input_bg: u32,
    pub popover_bg: u32,
    pub tooltip_bg: u32,
    // Typography
    pub text: u32,
    pub text_secondary: u32,
    pub dim: u32,
    pub muted_icon: u32,
    pub placeholder: u32,
    // Interactive
    pub hover: u32,
    pub selected: u32,
    // Borders & scrollbars
    pub line: u32,
    pub line_subtle: u32,
    pub line_active: u32,
    pub scrollbar_thumb: u32,
    pub scrollbar_thumb_hover: u32,
    // Badges
    pub badge_bg: u32,
    pub badge_text: u32,
    // Default accent
    pub accent: u32,
    pub accent_ink: u32,
    // Semantic status colors
    pub ok: u32,
    pub warn: u32,
    pub bad: u32,
    pub info: u32,
    pub downloading: u32,
    pub queued: u32,
    pub paused: u32,
    pub completed: u32,
    pub failed: u32,
    pub deleted: u32,
    pub on_danger: u32,
}

/// Complete metadata and color specification for a theme.
/// Structured so custom theme import/export can reuse the same model later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemeSpec {
    pub id: ThemeId,
    pub name: &'static str,
    pub appearance: ThemeAppearance,
    pub palette: ThemePaletteSpec,
}

pub const THEME_DEFAULT_DARK: ThemeSpec = ThemeSpec {
    id: ThemeId::DefaultDark,
    name: "Default Dark",
    appearance: ThemeAppearance::Dark,
    palette: ThemePaletteSpec {
        bg: 0x17181b,
        rail: 0x121316,
        console_bg: 0x0e0f12,
        elevated: 0x1d1f24,
        input_bg: 0x121316,
        popover_bg: 0x1c1e23,
        tooltip_bg: 0x22242a,
        text: 0xedeef2,
        text_secondary: 0xb4b9c5,
        dim: 0xa1a6b1,
        muted_icon: 0x6d727e,
        placeholder: 0x767c88,
        hover: 0x2f333d,
        selected: 0x3d424f,
        line: 0x2c2e34,
        line_subtle: 0x23252b,
        line_active: 0x4b5160,
        scrollbar_thumb: 0x454954,
        scrollbar_thumb_hover: 0x616775,
        badge_bg: 0x22242a,
        badge_text: 0xb4b9c5,
        accent: 0xaac4ff,
        accent_ink: 0x14213b,
        ok: 0x80d8b0,
        warn: 0xeab308,
        bad: 0xff938f,
        info: 0xaac4ff,
        downloading: 0xaac4ff,
        queued: 0xa1a6b1,
        paused: 0xeab308,
        completed: 0x80d8b0,
        failed: 0xff938f,
        deleted: 0xff938f,
        on_danger: 0xffffff,
    },
};

pub const THEME_DEFAULT_LIGHT: ThemeSpec = ThemeSpec {
    id: ThemeId::DefaultLight,
    name: "Default Light",
    appearance: ThemeAppearance::Light,
    palette: ThemePaletteSpec {
        bg: 0xffffff,
        rail: 0xf6f7fa,
        console_bg: 0xf1f3f7,
        elevated: 0xffffff,
        input_bg: 0xf6f7fa,
        popover_bg: 0xffffff,
        tooltip_bg: 0xffffff,
        text: 0x20232a,
        text_secondary: 0x4b5260,
        dim: 0x626976,
        muted_icon: 0x7c8391,
        placeholder: 0x7a818f,
        hover: 0xe2e6ef,
        selected: 0xd1d8e6,
        line: 0xe2e4ea,
        line_subtle: 0xebedf2,
        line_active: 0xb6becd,
        scrollbar_thumb: 0xc2c7d1,
        scrollbar_thumb_hover: 0x9aa2b0,
        badge_bg: 0xe4e8f0,
        badge_text: 0x4b5260,
        accent: 0x355ece,
        accent_ink: 0xffffff,
        ok: 0x137555,
        warn: 0xb7791f,
        bad: 0xb33940,
        info: 0x355ece,
        downloading: 0x355ece,
        queued: 0x626976,
        paused: 0xb7791f,
        completed: 0x137555,
        failed: 0xb33940,
        deleted: 0xb33940,
        on_danger: 0xffffff,
    },
};

/// Catppuccin Latte (MIT License — https://github.com/catppuccin/catppuccin).
pub const THEME_CATPPUCCIN_LATTE: ThemeSpec = ThemeSpec {
    id: ThemeId::CatppuccinLatte,
    name: "Catppuccin Latte",
    appearance: ThemeAppearance::Light,
    palette: ThemePaletteSpec {
        bg: 0xeff1f5,
        rail: 0xe6e9ef,
        console_bg: 0xdce0e8,
        elevated: 0xf4f5f8,
        input_bg: 0xe6e9ef,
        popover_bg: 0xeff1f5,
        tooltip_bg: 0xf4f5f8,
        text: 0x4c4f69,
        text_secondary: 0x5c5f77,
        dim: 0x6c6f85,
        muted_icon: 0x7c7f93,
        placeholder: 0x8c8fa1,
        hover: 0xd8dce5,
        selected: 0xc5cad7,
        line: 0xbcc0cc,
        line_subtle: 0xd2d6e0,
        line_active: 0x9ca0b0,
        scrollbar_thumb: 0xb4b8c5,
        scrollbar_thumb_hover: 0x9499a9,
        badge_bg: 0xdce0e8,
        badge_text: 0x4c4f69,
        accent: 0x1e66f5,
        accent_ink: 0xffffff,
        ok: 0x2d7a1d,
        warn: 0xa6630a,
        bad: 0xc41236,
        info: 0x15788c,
        downloading: 0x1e66f5,
        queued: 0x6c6f85,
        paused: 0xa6630a,
        completed: 0x2d7a1d,
        failed: 0xc41236,
        deleted: 0xc41236,
        on_danger: 0xffffff,
    },
};

/// Catppuccin Mocha (MIT License — https://github.com/catppuccin/catppuccin).
pub const THEME_CATPPUCCIN_MOCHA: ThemeSpec = ThemeSpec {
    id: ThemeId::CatppuccinMocha,
    name: "Catppuccin Mocha",
    appearance: ThemeAppearance::Dark,
    palette: ThemePaletteSpec {
        bg: 0x1e1e2e,
        rail: 0x181825,
        console_bg: 0x11111b,
        elevated: 0x252637,
        input_bg: 0x181825,
        popover_bg: 0x242536,
        tooltip_bg: 0x313244,
        text: 0xcdd6f4,
        text_secondary: 0xbac2de,
        dim: 0xa6adc8,
        muted_icon: 0x7f849c,
        placeholder: 0x74788f,
        hover: 0x313244,
        selected: 0x45475a,
        line: 0x393b4d,
        line_subtle: 0x2c2d3e,
        line_active: 0x585b70,
        scrollbar_thumb: 0x4c4f66,
        scrollbar_thumb_hover: 0x686b82,
        badge_bg: 0x313244,
        badge_text: 0xcdd6f4,
        accent: 0x89b4fa,
        accent_ink: 0x11111b,
        ok: 0xa6e3a1,
        warn: 0xf9e2af,
        bad: 0xf38ba8,
        info: 0x74c7ec,
        downloading: 0x89b4fa,
        queued: 0xa6adc8,
        paused: 0xf9e2af,
        completed: 0xa6e3a1,
        failed: 0xf38ba8,
        deleted: 0xf38ba8,
        on_danger: 0x11111b,
    },
};

/// Nord (MIT License — https://github.com/nordtheme/nord).
pub const THEME_NORD: ThemeSpec = ThemeSpec {
    id: ThemeId::Nord,
    name: "Nord",
    appearance: ThemeAppearance::Dark,
    palette: ThemePaletteSpec {
        bg: 0x2e3440,
        rail: 0x272c36,
        console_bg: 0x222630,
        elevated: 0x343b49,
        input_bg: 0x272c36,
        popover_bg: 0x323946,
        tooltip_bg: 0x3b4252,
        text: 0xeceff4,
        text_secondary: 0xe5e9f0,
        dim: 0xc8d0de,
        muted_icon: 0x8994a7,
        placeholder: 0x818ca0,
        hover: 0x3b4252,
        selected: 0x434c5e,
        line: 0x434c5e,
        line_subtle: 0x383f4d,
        line_active: 0x5c677d,
        scrollbar_thumb: 0x4c566a,
        scrollbar_thumb_hover: 0x67748d,
        badge_bg: 0x3b4252,
        badge_text: 0xe5e9f0,
        accent: 0x88c0d0,
        accent_ink: 0x242933,
        ok: 0xa3be8c,
        warn: 0xebcb8b,
        bad: 0xd0747d,
        info: 0x81a1c1,
        downloading: 0x88c0d0,
        queued: 0xc8d0de,
        paused: 0xebcb8b,
        completed: 0xa3be8c,
        failed: 0xd0747d,
        deleted: 0xd0747d,
        on_danger: 0xffffff,
    },
};

/// Gruvbox Dark (MIT License — https://github.com/morhetz/gruvbox).
pub const THEME_GRUVBOX_DARK: ThemeSpec = ThemeSpec {
    id: ThemeId::GruvboxDark,
    name: "Gruvbox Dark",
    appearance: ThemeAppearance::Dark,
    palette: ThemePaletteSpec {
        bg: 0x282828,
        rail: 0x1d2021,
        console_bg: 0x181a1b,
        elevated: 0x32302f,
        input_bg: 0x1d2021,
        popover_bg: 0x302e2c,
        tooltip_bg: 0x3c3836,
        text: 0xebdbb2,
        text_secondary: 0xd5c4a1,
        dim: 0xbdae93,
        muted_icon: 0x928374,
        placeholder: 0x8d7f70,
        hover: 0x3c3836,
        selected: 0x504945,
        line: 0x4b4440,
        line_subtle: 0x383431,
        line_active: 0x665c54,
        scrollbar_thumb: 0x5c534c,
        scrollbar_thumb_hover: 0x7c6f64,
        badge_bg: 0x3c3836,
        badge_text: 0xebdbb2,
        accent: 0xfabd2f,
        accent_ink: 0x1d2021,
        ok: 0xb8bb26,
        warn: 0xfe8019,
        bad: 0xfb6452,
        info: 0x83a598,
        downloading: 0xfabd2f,
        queued: 0xbdae93,
        paused: 0xfe8019,
        completed: 0xb8bb26,
        failed: 0xfb6452,
        deleted: 0xfb6452,
        on_danger: 0x1d2021,
    },
};

/// Gruvbox Light (MIT License — https://github.com/morhetz/gruvbox).
pub const THEME_GRUVBOX_LIGHT: ThemeSpec = ThemeSpec {
    id: ThemeId::GruvboxLight,
    name: "Gruvbox Light",
    appearance: ThemeAppearance::Light,
    palette: ThemePaletteSpec {
        bg: 0xfbf1c7,
        rail: 0xf2e5bc,
        console_bg: 0xe9dab0,
        elevated: 0xfdf5d5,
        input_bg: 0xf2e5bc,
        popover_bg: 0xfbf1c7,
        tooltip_bg: 0xfdf5d5,
        text: 0x3c3836,
        text_secondary: 0x504945,
        dim: 0x665c54,
        muted_icon: 0x7c6f64,
        placeholder: 0x83766a,
        hover: 0xe4d5a7,
        selected: 0xd5c496,
        line: 0xcbbaa0,
        line_subtle: 0xdcccaa,
        line_active: 0xa89984,
        scrollbar_thumb: 0xc2b18d,
        scrollbar_thumb_hover: 0x9c8c72,
        badge_bg: 0xe8d9ae,
        badge_text: 0x3c3836,
        accent: 0x076678,
        accent_ink: 0xfbf1c7,
        ok: 0x66620b,
        warn: 0xa33603,
        bad: 0x9d0006,
        info: 0x076678,
        downloading: 0x076678,
        queued: 0x665c54,
        paused: 0xa33603,
        completed: 0x66620b,
        failed: 0x9d0006,
        deleted: 0x9d0006,
        on_danger: 0xfbf1c7,
    },
};

/// Tokyo Night (MIT License — https://github.com/enkia/tokyo-night-vscode-theme).
pub const THEME_TOKYO_NIGHT: ThemeSpec = ThemeSpec {
    id: ThemeId::TokyoNight,
    name: "Tokyo Night",
    appearance: ThemeAppearance::Dark,
    palette: ThemePaletteSpec {
        bg: 0x1a1b26,
        rail: 0x16161e,
        console_bg: 0x12131a,
        elevated: 0x222436,
        input_bg: 0x16161e,
        popover_bg: 0x202333,
        tooltip_bg: 0x292e42,
        text: 0xc0caf5,
        text_secondary: 0xa9b1d6,
        dim: 0x9aa5ce,
        muted_icon: 0x737aa2,
        placeholder: 0x6b749c,
        hover: 0x292e42,
        selected: 0x33467c,
        line: 0x343a54,
        line_subtle: 0x25293c,
        line_active: 0x545c7e,
        scrollbar_thumb: 0x414868,
        scrollbar_thumb_hover: 0x5b638a,
        badge_bg: 0x24283b,
        badge_text: 0xc0caf5,
        accent: 0x7aa2f7,
        accent_ink: 0x15161e,
        ok: 0x9ece6a,
        warn: 0xe0af68,
        bad: 0xf7768e,
        info: 0x7dcfff,
        downloading: 0x7aa2f7,
        queued: 0x9aa5ce,
        paused: 0xe0af68,
        completed: 0x9ece6a,
        failed: 0xf7768e,
        deleted: 0xf7768e,
        on_danger: 0x15161e,
    },
};

fn srgb_to_linear(channel: u8) -> f32 {
    let c = channel as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Relative luminance (WCAG 2.1) in `[0.0, 1.0]` for an `0xRRGGBB` color.
pub fn relative_luminance(rgb: u32) -> f32 {
    let r = ((rgb >> 16) & 0xff) as u8;
    let g = ((rgb >> 8) & 0xff) as u8;
    let b = (rgb & 0xff) as u8;
    0.2126 * srgb_to_linear(r) + 0.7152 * srgb_to_linear(g) + 0.0722 * srgb_to_linear(b)
}

/// WCAG contrast ratio between two `0xRRGGBB` colors (`1.0` to `21.0`).
pub fn contrast_ratio(fg: u32, bg: u32) -> f32 {
    let l1 = relative_luminance(fg);
    let l2 = relative_luminance(bg);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

/// Linearly blends two `0xRRGGBB` colors (`t = 0.0` -> `a`, `t = 1.0` -> `b`).
pub fn mix_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |shift: u32| -> u32 {
        let ca = ((a >> shift) & 0xff) as f32;
        let cb = ((b >> shift) & 0xff) as f32;
        (ca + (cb - ca) * t).round().clamp(0.0, 255.0) as u32
    };
    (lerp(16) << 16) | (lerp(8) << 8) | lerp(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn theme_ids_are_unique_and_round_trip() {
        let mut ids = HashSet::new();
        for id in ThemeId::ALL {
            assert!(ids.insert(id.id()), "duplicate theme id: {}", id.id());
            assert_eq!(ThemeId::from_stored(id.id()), Some(id));
            assert_eq!(ThemeId::ALL[0].spec().id, ThemeId::DefaultDark);
            assert_eq!(id.spec().id, id);
            assert_eq!(id.spec().name, id.display_name());
            assert_eq!(id.spec().appearance, id.appearance());
        }
    }

    #[test]
    fn migrates_legacy_and_invalid_preferences_safely() {
        assert_eq!(
            ThemePreference::parse("Dark"),
            ThemePreference::Theme(ThemeId::DefaultDark)
        );
        assert_eq!(
            ThemePreference::parse("Light"),
            ThemePreference::Theme(ThemeId::DefaultLight)
        );
        assert_eq!(ThemePreference::parse("Automatic"), ThemePreference::System);
        assert_eq!(ThemePreference::parse("system"), ThemePreference::System);
        assert_eq!(
            ThemePreference::parse("unknown-theme"),
            ThemePreference::Theme(ThemeId::DefaultDark)
        );
        assert_eq!(ThemePreference::System.resolve(true), ThemeId::DefaultDark);
        assert_eq!(
            ThemePreference::System.resolve(false),
            ThemeId::DefaultLight
        );
    }

    #[test]
    fn default_themes_preserve_original_palette_values() {
        let dark = ThemeId::DefaultDark.spec().palette;
        assert_eq!(dark.bg, 0x17181b);
        assert_eq!(dark.rail, 0x121316);
        assert_eq!(dark.console_bg, 0x0e0f12);
        assert_eq!(dark.line, 0x2c2e34);
        assert_eq!(dark.hover, 0x2f333d);
        assert_eq!(dark.selected, 0x3d424f);
        assert_eq!(dark.text, 0xedeef2);
        assert_eq!(dark.dim, 0xa1a6b1);
        assert_eq!(dark.accent, 0xaac4ff);
        assert_eq!(dark.accent_ink, 0x14213b);

        let light = ThemeId::DefaultLight.spec().palette;
        assert_eq!(light.bg, 0xffffff);
        assert_eq!(light.rail, 0xf6f7fa);
        assert_eq!(light.console_bg, 0xf1f3f7);
        assert_eq!(light.line, 0xe2e4ea);
        assert_eq!(light.hover, 0xe2e6ef);
        assert_eq!(light.selected, 0xd1d8e6);
        assert_eq!(light.text, 0x20232a);
        assert_eq!(light.dim, 0x626976);
        assert_eq!(light.accent, 0x355ece);
        assert_eq!(light.accent_ink, 0xffffff);
    }

    #[test]
    fn all_builtin_themes_meet_readability_contrast() {
        for id in ThemeId::ALL {
            let p = id.spec().palette;
            let text_bg = contrast_ratio(p.text, p.bg);
            let dim_bg = contrast_ratio(p.dim, p.bg);
            let rail_text = contrast_ratio(p.text, p.rail);
            let pop_text = contrast_ratio(p.text, p.popover_bg);
            let tooltip_text = contrast_ratio(p.text, p.tooltip_bg);
            let tooltip_secondary = contrast_ratio(p.text_secondary, p.tooltip_bg);
            let kbd_secondary = contrast_ratio(p.text_secondary, p.badge_bg);
            let accent_fg = contrast_ratio(p.accent_ink, p.accent);
            let ok_bg = contrast_ratio(p.ok, p.bg);
            let warn_bg = contrast_ratio(p.warn, p.bg);
            let bad_bg = contrast_ratio(p.bad, p.bg);
            assert!(
                text_bg >= 7.0,
                "{id:?} text/bg contrast too low: {text_bg:.2}"
            );
            assert!(dim_bg >= 4.0, "{id:?} dim/bg contrast too low: {dim_bg:.2}");
            assert!(
                rail_text >= 6.0,
                "{id:?} text/rail contrast too low: {rail_text:.2}"
            );
            assert!(
                pop_text >= 6.0,
                "{id:?} text/popover contrast too low: {pop_text:.2}"
            );
            assert!(
                tooltip_text >= 7.0,
                "{id:?} text/tooltip_bg contrast too low: {tooltip_text:.2}"
            );
            assert!(
                tooltip_secondary >= 4.5,
                "{id:?} text_secondary/tooltip_bg contrast too low: {tooltip_secondary:.2}"
            );
            assert!(
                kbd_secondary >= 4.5,
                "{id:?} text_secondary/badge_bg contrast too low: {kbd_secondary:.2}"
            );
            assert!(
                accent_fg >= 4.5,
                "{id:?} accent_ink/accent contrast too low: {accent_fg:.2}"
            );
            assert!(ok_bg >= 3.5, "{id:?} ok/bg contrast too low: {ok_bg:.2}");
            assert!(
                warn_bg >= 3.5,
                "{id:?} warn/bg contrast too low: {warn_bg:.2}"
            );
            assert!(bad_bg >= 3.5, "{id:?} bad/bg contrast too low: {bad_bg:.2}");
            // Verify opaque accent hover/pressed colors differ visibly from base accent.
            let hover = mix_rgb(p.accent, p.accent_ink, 0.14);
            let pressed = mix_rgb(p.accent, p.accent_ink, 0.24);
            assert_ne!(hover, p.accent, "{id:?} accent hover matches base");
            assert_ne!(pressed, hover, "{id:?} accent pressed matches hover");
        }
    }
}
