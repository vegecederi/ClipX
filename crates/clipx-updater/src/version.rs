//! Version parsing and numeric comparison tailored to ClipX release tags (`v26.3`, `v26.10`, `26.3.0`).
use std::cmp::Ordering;
use std::fmt;

/// Parsed ClipX release version (major, minor, patch).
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

    /// Parses a stable ClipX version string or tag such as `"v26.4"`, `"26.4"`, `"v26.10.1"`, or `"26.3.0"`.
    /// Rejects pre-release tags (`-alpha`, `-beta`, `-rc`, etc.), empty parts, non-ASCII digits,
    /// leading/trailing whitespace, or invalid component counts.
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

    /// Returns the short tag form used by ClipX releases (e.g. `"v26.4"` or `"v26.4.1"`).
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
            ClipxVersion::parse_stable("v26.4"),
            Some(ClipxVersion::new(26, 4, 0))
        );
        assert_eq!(
            ClipxVersion::parse_stable("26.3.0"),
            Some(ClipxVersion::new(26, 3, 0))
        );
        assert_eq!(
            ClipxVersion::parse_stable("v26.10"),
            Some(ClipxVersion::new(26, 10, 0))
        );
        assert_eq!(
            ClipxVersion::parse_stable("v26.10.2"),
            Some(ClipxVersion::new(26, 10, 2))
        );
    }

    #[test]
    fn rejects_prereleases_and_malformed_tags() {
        for bad in [
            "",
            "v26.1-alpha",
            "v26.4-beta.1",
            "v26.4-rc1",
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
    fn numeric_comparison_handles_v26_9_vs_v26_10_and_blocks_downgrades() {
        let v26_3 = ClipxVersion::parse_stable("26.3.0").unwrap();
        let v26_4 = ClipxVersion::parse_stable("v26.4").unwrap();
        let v26_9 = ClipxVersion::parse_stable("v26.9").unwrap();
        let v26_10 = ClipxVersion::parse_stable("v26.10").unwrap();
        let v26_10_1 = ClipxVersion::parse_stable("v26.10.1").unwrap();
        let v27_0 = ClipxVersion::parse_stable("v27.0").unwrap();

        assert!(v26_10.is_newer_than(v26_9));
        assert!(!v26_9.is_newer_than(v26_10));
        assert!(v26_10_1.is_newer_than(v26_10));
        assert!(v26_4.is_newer_than(v26_3));
        assert!(v27_0.is_newer_than(v26_10_1));
        assert!(!v26_3.is_newer_than(ClipxVersion::new(26, 3, 0)));
    }
}
