//! ClipX Auto Updater — modular, fail-closed update checking, Sigstore provenance
//! verification, streaming download with progress/cancellation, and safe platform installation.
pub mod github;
pub mod install;
pub mod service;
pub mod sigstore;
mod sigstore_roots;
pub mod version;

pub use github::{
    CheckOutcome, OFFICIAL_RELEASES_URL, OFFICIAL_REPO_SLUG, OFFICIAL_REPO_URL, PlatformTarget,
    RateLimitError, ReleaseAssetInfo, ReleaseMetadata, ReleaseSource,
};
pub use install::InstallMode;
pub use service::{
    DEFAULT_CHECK_INTERVAL, STARTUP_CHECK_DELAY, UpdateState, UpdaterClient, UpdaterEvent,
    UpdaterRequest, UpdaterStartConfig, start_updater,
};
pub use sigstore::{ExpectedProvenance, VerifiedProvenance, verify_github_attestations};
pub use version::ClipxVersion;
