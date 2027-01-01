//! Version parsing and numeric comparison tailored to ClipX CalVer release tags
//! (`v26.3`, `v26.4`, `v26.4.1`, `v26.4.10`, `v26.5`, `v27.1`).
use std::cmp::Ordering;
use std::fmt;

/// Parsed ClipX stable release version (major, minor, patch).
///
/// Pre-release and build-metadata suffixes are intentionally rejected for stable
/// release matching so drafts, alphas, betas, and RCs are never offered as updates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClipxVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl ClipxVersion {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Parses a stable numeric ClipX version string or tag such as `"v26.4"`,
    /// `"26.4"`, `"v26.4.1"`, `"v26.4.10"`, `"v26.5"`, or `"27.1.0"`.
    /// Rejects non-numeric suffixes, pre-release tags (`-alpha`, `-beta`, `-rc`, etc.),
    /// empty parts, non-ASCII digits, leading/trailing whitespace, or invalid counts.
    pub fn parse_stable(raw: &str) -> Option<Self> {
        if raw.is_empty() || raw != raw.trim() {
            return None;
        }
        let body = raw.strip_prefix('v').unwrap_or(raw);
        if body.is_empty() || !body.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
            return None;
        }
        let parts: Vec<&str> = body.split('.').collect();
        if !(2..=3).contains(&parts.len()) {
            return None;
        }
        let parse_part = |s: &str| -> Option<u32> {
            if s.is_empty() || s.len() > 6 {
                return None;
            }
            s.parse::<u32>().ok()
        };
        let major = parse_part(parts[0])?;
        let minor = parse_part(parts[1])?;
        let patch = if parts.len() == 3 {
            parse_part(parts[2])?
        } else {
            0
        };
        Some(Self {
            major,
            minor,
            patch,
        })
    }

    /// Returns `true` if `self` is strictly newer than `installed`.
    pub fn is_newer_than(self, installed: Self) -> bool {
        self > installed
    }

    /// Returns the official tag form used by ClipX releases (e.g. `"v26.4"` or `"v26.4.1"`).
    pub fn to_tag(self) -> String {
        if self.patch == 0 {
            format!("v{}.{}", self.major, self.minor)
        } else {
            format!("v{}.{}.{}", self.major, self.minor, self.patch)
        }
    }

    /// Returns the filename version form used by ClipX installers (e.g. `"26.4"` or `"26.4.1"`).
    pub fn to_asset_version(self) -> String {
        if self.patch == 0 {
            format!("{}.{}", self.major, self.minor)
        } else {
            format!("{}.{}.{}", self.major, self.minor, self.patch)
        }
    }
}

impl Ord for ClipxVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch))
    }
}

impl PartialOrd for ClipxVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for ClipxVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_tag())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_stable_versions() {
        assert_eq!(
            ClipxVersion::parse_stable("v26.3"),
            Some(ClipxVersion::new(26, 3, 0))
        );
        assert_eq!(
            ClipxVersion::parse_stable("v26.4"),
            Some(ClipxVersion::new(26, 4, 0))
        );
        assert_eq!(
            ClipxVersion::parse_stable("26.4.1"),
            Some(ClipxVersion::new(26, 4, 1))
        );
        assert_eq!(
            ClipxVersion::parse_stable("v26.4.10"),
            Some(ClipxVersion::new(26, 4, 10))
        );
        assert_eq!(
            ClipxVersion::parse_stable("v26.5"),
            Some(ClipxVersion::new(26, 5, 0))
        );
        assert_eq!(
            ClipxVersion::parse_stable("v27.1"),
            Some(ClipxVersion::new(27, 1, 0))
        );
        assert_eq!(ClipxVersion::new(26, 4, 0).to_tag(), "v26.4");
        assert_eq!(ClipxVersion::new(26, 4, 1).to_tag(), "v26.4.1");
        assert_eq!(ClipxVersion::new(26, 4, 10).to_asset_version(), "26.4.10");
    }

    #[test]
    fn rejects_prereleases_and_malformed_tags() {
        for bad in [
            "",
            "v26.1-alpha",
            "v26.4-beta.1",
            "v26.4-rc1",
            "v26.4-hotfix.1",
            "26.4+build.1",
            "V26.4",
            "v26",
            "v26.4.0.1",
            "v26..4",
            " v26.4",
            "latest",
        ] {
            assert_eq!(
                ClipxVersion::parse_stable(bad),
                None,
                "should reject {bad:?}"
            );
        }
    }

    #[test]
    fn numeric_comparison_handles_calver_patch_and_multi_digits() {
        let chain = [
            "v26.3", "v26.4", "v26.4.1", "v26.4.2", "v26.4.10", "v26.5", "v27.1",
        ]
        .map(|s| ClipxVersion::parse_stable(s).unwrap());

        for pair in chain.windows(2) {
            assert!(pair[1].is_newer_than(pair[0]), "{} > {}", pair[1], pair[0]);
            assert!(
                !pair[0].is_newer_than(pair[1]),
                "{} !> {}",
                pair[0],
                pair[1]
            );
        }
        assert_eq!(
            ClipxVersion::parse_stable("v26.4.1"),
            ClipxVersion::parse_stable("26.4.1")
        );
        assert!(!chain[2].is_newer_than(ClipxVersion::new(26, 4, 1)));
    }
}
