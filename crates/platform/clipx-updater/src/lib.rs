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
pub use install::{
    InstallMode, PendingLaunchRecord, StagedUpdateManifest, StartupUpdateOutcome, UpdateDbSnapshot,
    UpdaterLock,
};
pub use service::{
    DEFAULT_CHECK_INTERVAL, MIN_AUTO_CHECK_COOLDOWN_SECS, PendingExitApply, STARTUP_CHECK_DELAY,
    StartupUpdateNotice, UpdateState, UpdaterClient, UpdaterEvent, UpdaterRequest,
    UpdaterStartConfig, retry_backoff_delay, start_updater,
};
pub use sigstore::{ExpectedProvenance, VerifiedProvenance, verify_github_attestations};
pub use version::ClipxVersion;
