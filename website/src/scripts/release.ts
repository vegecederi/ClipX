import {
  detectVisitorOS,
  formatBytes,
  formatReleaseDate,
  formatStarCount,
  GITHUB_LATEST_RELEASE_PAGE,
  loadGitHubData,
  type GitHubLoadResult,
  type LatestReleaseData,
  type ReleaseAsset,
  type VisitorOS,
} from '../lib/github';

function applyOSLabels(os: VisitorOS, release: LatestReleaseData | null): void {
  const primaryLink = document.querySelector<HTMLAnchorElement>('[data-primary-download-link]');
  const primaryLabel = document.querySelector<HTMLElement>('[data-primary-download-label]');

  if (primaryLabel && primaryLink) {
    if (os === 'linux') {
      primaryLabel.textContent = 'Download for Linux';
      primaryLink.href = release?.assets.linuxAppImage?.downloadUrl ?? GITHUB_LATEST_RELEASE_PAGE;
    } else if (os === 'windows') {
      primaryLabel.textContent = 'Download for Windows';
      primaryLink.href = release?.assets.windowsInstaller?.downloadUrl ?? GITHUB_LATEST_RELEASE_PAGE;
    } else {
      primaryLabel.textContent = 'Download ClipX';
      primaryLink.href = release?.htmlUrl ?? GITHUB_LATEST_RELEASE_PAGE;
    }
  }

  for (const tag of document.querySelectorAll<HTMLElement>('[data-recommended-tag]')) {
    tag.hidden = tag.dataset.recommendedTag !== os;
  }

  for (const card of document.querySelectorAll<HTMLElement>('[data-platform-card]')) {
    const isMatch = card.dataset.platformCard === os;
    card.dataset.recommended = isMatch ? 'true' : 'false';
  }

  for (const badge of document.querySelectorAll<HTMLElement>('[data-recommended-badge]')) {
    badge.hidden = badge.dataset.recommendedBadge !== os;
  }
}

function applyStars(stars: number | null): void {
  const countEl = document.querySelector<HTMLElement>('[data-github-stars]');
  const linkEl = document.querySelector<HTMLAnchorElement>('[data-github-stars-link]');
  if (!countEl) return;

  if (stars !== null) {
    const formatted = formatStarCount(stars);
    countEl.textContent = formatted;
    if (linkEl) {
      linkEl.setAttribute('aria-label', `${formatted} GitHub stars — Star ClipX on GitHub`);
    }
  } else {
    countEl.textContent = '—';
  }
}

function applyHeroRelease(release: LatestReleaseData | null, source: GitHubLoadResult['source']): void {
  const pillText = document.querySelector<HTMLElement>('[data-release-pill-text]');
  if (pillText) {
    if (release) {
      pillText.textContent = `${release.tagName} – Stable`;
    } else if (source === 'fallback') {
      pillText.textContent = 'Latest release on GitHub';
    }
  }

  const updateMenuAsset = (
    platform: 'linux' | 'windows',
    asset: ReleaseAsset | null,
    fallbackLabel: string,
  ): void => {
    const link = document.querySelector<HTMLAnchorElement>(`[data-menu-asset="${platform}"]`);
    const meta = document.querySelector<HTMLElement>(`[data-menu-asset-meta="${platform}"]`);
    if (link) {
      link.href = asset?.downloadUrl ?? release?.htmlUrl ?? GITHUB_LATEST_RELEASE_PAGE;
    }
    if (meta) {
      if (asset) {
        meta.textContent = `${fallbackLabel} · ${formatBytes(asset.size)}`;
      } else {
        meta.textContent = fallbackLabel;
      }
    }
  };

  updateMenuAsset('linux', release?.assets.linuxAppImage ?? null, 'x86_64 AppImage');
  updateMenuAsset('windows', release?.assets.windowsInstaller ?? null, 'x86_64 Installer (.exe)');
}

function applyDownloadPage(result: GitHubLoadResult, os: VisitorOS): void {
  const versionEl = document.querySelector<HTMLElement>('[data-dl-version]');
  const dateEl = document.querySelector<HTMLElement>('[data-dl-date]');
  const releaseLink = document.querySelector<HTMLAnchorElement>('[data-dl-release-link]');
  const noticeEl = document.querySelector<HTMLElement>('[data-dl-notice]');

  if (!versionEl && !noticeEl) return;

  const { release } = result.snapshot;

  if (versionEl) {
    versionEl.textContent = release ? release.tagName : 'See GitHub Releases';
  }

  if (dateEl) {
    const formattedDate = release ? formatReleaseDate(release.publishedAt) : '';
    dateEl.textContent = formattedDate ? `Published ${formattedDate}` : '';
  }

  if (releaseLink && release) {
    releaseLink.href = release.htmlUrl;
    releaseLink.textContent = `View ${release.tagName} on GitHub`;
  }

  const updatePlatformCard = (
    platform: 'linux' | 'windows',
    asset: ReleaseAsset | null,
    sbom: ReleaseAsset | null,
    defaultBtnLabel: string,
    fallbackPkg: string,
  ): void => {
    const nameEl = document.querySelector<HTMLElement>(`[data-dl-asset-name="${platform}"]`);
    const sizeEl = document.querySelector<HTMLElement>(`[data-dl-asset-size="${platform}"]`);
    const linkEl = document.querySelector<HTMLAnchorElement>(`[data-dl-asset-link="${platform}"]`);
    const btnEl = document.querySelector<HTMLElement>(`[data-dl-asset-btn="${platform}"]`);
    const sbomEl = document.querySelector<HTMLAnchorElement>(`[data-dl-sbom-link="${platform}"]`);

    if (nameEl) {
      nameEl.textContent = asset ? asset.name : fallbackPkg;
    }
    if (sizeEl) {
      sizeEl.textContent = asset ? formatBytes(asset.size) : 'Available on GitHub';
    }
    if (linkEl) {
      linkEl.href = asset?.downloadUrl ?? release?.htmlUrl ?? GITHUB_LATEST_RELEASE_PAGE;
    }
    if (btnEl) {
      btnEl.textContent = asset ? defaultBtnLabel : 'Open GitHub Releases';
    }
    if (sbomEl) {
      if (sbom) {
        sbomEl.href = sbom.downloadUrl;
        sbomEl.hidden = false;
      } else {
        sbomEl.hidden = true;
      }
    }
  };

  updatePlatformCard(
    'linux',
    release?.assets.linuxAppImage ?? null,
    release?.assets.linuxSbom ?? null,
    'Download AppImage',
    '.AppImage (see GitHub Releases)',
  );

  updatePlatformCard(
    'windows',
    release?.assets.windowsInstaller ?? null,
    release?.assets.windowsSbom ?? null,
    'Download Installer',
    '.exe installer (see GitHub Releases)',
  );

  const checksumsLink = document.querySelector<HTMLAnchorElement>('[data-dl-checksums-link]');
  const checksumsLabel = document.querySelector<HTMLElement>('[data-dl-checksums-label]');
  if (checksumsLink && checksumsLabel) {
    if (release?.assets.checksums) {
      checksumsLink.href = release.assets.checksums.downloadUrl;
      checksumsLabel.textContent = `${release.assets.checksums.name} (${formatBytes(release.assets.checksums.size)})`;
    } else {
      checksumsLink.href = release?.htmlUrl ?? GITHUB_LATEST_RELEASE_PAGE;
      checksumsLabel.textContent = 'SHA256SUMS.txt (GitHub Releases)';
    }
  }

  if (noticeEl) {
    if (result.source === 'fallback') {
      noticeEl.textContent = '';
      noticeEl.append('Could not load live release metadata from GitHub right now. Download links point directly to ');
      const fallbackAnchor = document.createElement('a');
      fallbackAnchor.href = GITHUB_LATEST_RELEASE_PAGE;
      fallbackAnchor.target = '_blank';
      fallbackAnchor.rel = 'noopener noreferrer';
      fallbackAnchor.textContent = 'the latest GitHub Release';
      noticeEl.append(fallbackAnchor, '.');
      noticeEl.hidden = false;
    } else if (result.source === 'stale-cache') {
      noticeEl.textContent =
        'Showing previously cached release metadata because GitHub API is temporarily unavailable or rate-limited.';
      noticeEl.hidden = false;
    } else if (os === 'macos') {
      noticeEl.textContent =
        'macOS detected: official ClipX builds currently target Windows (x86_64) and Linux (x86_64).';
      noticeEl.hidden = false;
    } else {
      noticeEl.hidden = true;
    }
  }
}

async function initReleaseHydration(): Promise<void> {
  const os = detectVisitorOS();
  applyOSLabels(os, null);

  const result = await loadGitHubData();
  applyStars(result.snapshot.repo?.stars ?? null);
  applyHeroRelease(result.snapshot.release, result.source);
  applyOSLabels(os, result.snapshot.release);
  applyDownloadPage(result, os);
}

void initReleaseHydration();
