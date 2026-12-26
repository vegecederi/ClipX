export const GITHUB_OWNER = 'vegecederi';
export const GITHUB_REPO = 'ClipX';
export const GITHUB_REPO_API = `https://api.github.com/repos/${GITHUB_OWNER}/${GITHUB_REPO}`;
export const GITHUB_LATEST_RELEASE_API = `${GITHUB_REPO_API}/releases/latest`;
export const GITHUB_RELEASES_PAGE = `https://github.com/${GITHUB_OWNER}/${GITHUB_REPO}/releases`;
export const GITHUB_LATEST_RELEASE_PAGE = `${GITHUB_RELEASES_PAGE}/latest`;

const CACHE_KEY = 'clipx-site:github:v1';
const CACHE_TTL_MS = 15 * 60 * 1000;
const FETCH_TIMEOUT_MS = 8000;

export type VisitorOS = 'windows' | 'linux' | 'macos' | 'other';

export interface ReleaseAsset {
  name: string;
  size: number;
  downloadUrl: string;
  contentType: string;
}

export interface ClassifiedAssets {
  windowsInstaller: ReleaseAsset | null;
  linuxAppImage: ReleaseAsset | null;
  checksums: ReleaseAsset | null;
  windowsSbom: ReleaseAsset | null;
  linuxSbom: ReleaseAsset | null;
}

export interface LatestReleaseData {
  tagName: string;
  name: string;
  htmlUrl: string;
  publishedAt: string;
  assets: ClassifiedAssets;
}

export interface RepoStatsData {
  stars: number | null;
}

export interface GitHubSnapshot {
  fetchedAt: number;
  release: LatestReleaseData | null;
  repo: RepoStatsData | null;
}

export interface GitHubLoadResult {
  snapshot: GitHubSnapshot;
  source: 'live' | 'cache' | 'stale-cache' | 'fallback';
  releaseError: boolean;
  repoError: boolean;
}

interface RawGitHubAsset {
  name?: unknown;
  size?: unknown;
  browser_download_url?: unknown;
  content_type?: unknown;
}

interface RawGitHubRelease {
  tag_name?: unknown;
  name?: unknown;
  html_url?: unknown;
  published_at?: unknown;
  draft?: unknown;
  prerelease?: unknown;
  assets?: unknown;
}

interface RawGitHubRepo {
  stargazers_count?: unknown;
}

interface NavigatorUADataLike {
  platform?: string;
}

export function isTrustedGitHubUrl(raw: unknown): raw is string {
  if (typeof raw !== 'string') return false;
  try {
    const url = new URL(raw);
    return (
      url.protocol === 'https:' &&
      url.hostname === 'github.com' &&
      url.pathname.startsWith(`/${GITHUB_OWNER}/${GITHUB_REPO}/`)
    );
  } catch {
    return false;
  }
}

function parseAsset(raw: unknown): ReleaseAsset | null {
  if (!raw || typeof raw !== 'object') return null;
  const candidate = raw as RawGitHubAsset;
  if (
    typeof candidate.name !== 'string' ||
    typeof candidate.size !== 'number' ||
    !Number.isFinite(candidate.size) ||
    candidate.size < 0 ||
    !isTrustedGitHubUrl(candidate.browser_download_url)
  ) {
    return null;
  }
  return {
    name: candidate.name,
    size: candidate.size,
    downloadUrl: candidate.browser_download_url,
    contentType: typeof candidate.content_type === 'string' ? candidate.content_type : '',
  };
}

export function classifyReleaseAssets(rawAssets: unknown): ClassifiedAssets {
  const result: ClassifiedAssets = {
    windowsInstaller: null,
    linuxAppImage: null,
    checksums: null,
    windowsSbom: null,
    linuxSbom: null,
  };
  if (!Array.isArray(rawAssets)) return result;

  const assets = rawAssets.map(parseAsset).filter((a): a is ReleaseAsset => a !== null);

  for (const asset of assets) {
    const lower = asset.name.toLowerCase();
    if (lower === 'sha256sums.txt' || lower.endsWith('/sha256sums.txt')) {
      result.checksums = asset;
    } else if (lower.endsWith('.cdx.json')) {
      if (lower.includes('windows')) result.windowsSbom = asset;
      else if (lower.includes('linux')) result.linuxSbom = asset;
    } else if (lower.endsWith('.exe') && lower.includes('windows')) {
      if (!result.windowsInstaller || lower.includes('setup') || lower.includes('x64')) {
        result.windowsInstaller = asset;
      }
    } else if (lower.endsWith('.appimage')) {
      if (!result.linuxAppImage || lower.includes('x86_64')) {
        result.linuxAppImage = asset;
      }
    }
  }

  return result;
}

function parseReleaseResponse(data: unknown): LatestReleaseData | null {
  if (!data || typeof data !== 'object') return null;
  const raw = data as RawGitHubRelease;
  if (raw.draft === true || raw.prerelease === true) return null;
  if (typeof raw.tag_name !== 'string' || !raw.tag_name.trim()) return null;

  const htmlUrl = isTrustedGitHubUrl(raw.html_url) ? raw.html_url : GITHUB_LATEST_RELEASE_PAGE;
  return {
    tagName: raw.tag_name.trim(),
    name: typeof raw.name === 'string' && raw.name.trim() ? raw.name.trim() : raw.tag_name.trim(),
    htmlUrl,
    publishedAt: typeof raw.published_at === 'string' ? raw.published_at : '',
    assets: classifyReleaseAssets(raw.assets),
  };
}

function parseRepoResponse(data: unknown): RepoStatsData | null {
  if (!data || typeof data !== 'object') return null;
  const raw = data as RawGitHubRepo;
  if (
    typeof raw.stargazers_count !== 'number' ||
    !Number.isFinite(raw.stargazers_count) ||
    raw.stargazers_count < 0
  ) {
    return null;
  }
  return { stars: Math.floor(raw.stargazers_count) };
}

function isValidCachedRelease(raw: unknown): raw is LatestReleaseData {
  if (!raw || typeof raw !== 'object') return false;
  const rel = raw as Partial<LatestReleaseData>;
  return (
    typeof rel.tagName === 'string' &&
    typeof rel.name === 'string' &&
    isTrustedGitHubUrl(rel.htmlUrl) &&
    typeof rel.publishedAt === 'string' &&
    rel.assets !== null &&
    typeof rel.assets === 'object'
  );
}

function readCache(): GitHubSnapshot | null {
  try {
    const raw = window.localStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<GitHubSnapshot>;
    if (typeof parsed.fetchedAt !== 'number' || !Number.isFinite(parsed.fetchedAt)) return null;

    const release = isValidCachedRelease(parsed.release) ? sanitizeRelease(parsed.release) : null;
    const stars =
      parsed.repo &&
      typeof parsed.repo.stars === 'number' &&
      Number.isFinite(parsed.repo.stars) &&
      parsed.repo.stars >= 0
        ? Math.floor(parsed.repo.stars)
        : null;

    return {
      fetchedAt: parsed.fetchedAt,
      release,
      repo: stars !== null ? { stars } : null,
    };
  } catch {
    return null;
  }
}

function sanitizeAsset(asset: ReleaseAsset | null | undefined): ReleaseAsset | null {
  if (!asset || !isTrustedGitHubUrl(asset.downloadUrl) || typeof asset.name !== 'string') {
    return null;
  }
  if (typeof asset.size !== 'number' || !Number.isFinite(asset.size) || asset.size < 0) {
    return null;
  }
  return asset;
}

function sanitizeRelease(release: LatestReleaseData): LatestReleaseData {
  return {
    tagName: release.tagName,
    name: release.name,
    htmlUrl: isTrustedGitHubUrl(release.htmlUrl) ? release.htmlUrl : GITHUB_LATEST_RELEASE_PAGE,
    publishedAt: release.publishedAt,
    assets: {
      windowsInstaller: sanitizeAsset(release.assets.windowsInstaller),
      linuxAppImage: sanitizeAsset(release.assets.linuxAppImage),
      checksums: sanitizeAsset(release.assets.checksums),
      windowsSbom: sanitizeAsset(release.assets.windowsSbom),
      linuxSbom: sanitizeAsset(release.assets.linuxSbom),
    },
  };
}

function writeCache(snapshot: GitHubSnapshot): void {
  try {
    window.localStorage.setItem(CACHE_KEY, JSON.stringify(snapshot));
  } catch {
    // Ignore storage quota or privacy-mode errors.
  }
}

async function fetchJsonWithTimeout(url: string): Promise<unknown> {
  const controller = new AbortController();
  const timeoutId = window.setTimeout(() => controller.abort(), FETCH_TIMEOUT_MS);
  try {
    const response = await fetch(url, {
      headers: { Accept: 'application/vnd.github+json' },
      signal: controller.signal,
    });
    if (!response.ok) {
      throw new Error(`GitHub API responded with ${response.status}`);
    }
    return await response.json();
  } finally {
    window.clearTimeout(timeoutId);
  }
}

export async function loadGitHubData(options: { forceRefresh?: boolean } = {}): Promise<GitHubLoadResult> {
  const cached = readCache();
  const now = Date.now();

  if (
    !options.forceRefresh &&
    cached &&
    now - cached.fetchedAt < CACHE_TTL_MS &&
    cached.release &&
    cached.repo
  ) {
    return {
      snapshot: cached,
      source: 'cache',
      releaseError: false,
      repoError: false,
    };
  }

  const [releaseRes, repoRes] = await Promise.allSettled([
    fetchJsonWithTimeout(GITHUB_LATEST_RELEASE_API),
    fetchJsonWithTimeout(GITHUB_REPO_API),
  ]);

  const liveRelease =
    releaseRes.status === 'fulfilled' ? parseReleaseResponse(releaseRes.value) : null;
  const liveRepo = repoRes.status === 'fulfilled' ? parseRepoResponse(repoRes.value) : null;

  const hasAnyLive = liveRelease !== null || liveRepo !== null;
  const snapshot: GitHubSnapshot = {
    fetchedAt: hasAnyLive ? now : (cached?.fetchedAt ?? 0),
    release: liveRelease ?? cached?.release ?? null,
    repo: liveRepo ?? cached?.repo ?? null,
  };

  if (hasAnyLive) {
    writeCache(snapshot);
    return {
      snapshot,
      source: 'live',
      releaseError: liveRelease === null,
      repoError: liveRepo === null,
    };
  }

  if (cached && (cached.release || cached.repo)) {
    return {
      snapshot: cached,
      source: 'stale-cache',
      releaseError: true,
      repoError: true,
    };
  }

  return {
    snapshot: { fetchedAt: 0, release: null, repo: null },
    source: 'fallback',
    releaseError: true,
    repoError: true,
  };
}

export function detectVisitorOS(): VisitorOS {
  const nav = navigator as Navigator & { userAgentData?: NavigatorUADataLike };
  const uaDataPlatform = (nav.userAgentData?.platform ?? '').toLowerCase();
  const ua = (navigator.userAgent ?? '').toLowerCase();

  if (uaDataPlatform.includes('win')) return 'windows';
  if (uaDataPlatform.includes('mac') || uaDataPlatform.includes('darwin')) return 'macos';
  if (uaDataPlatform.includes('android') || uaDataPlatform.includes('ios')) return 'other';
  if (uaDataPlatform.includes('linux') || uaDataPlatform.includes('cros')) return 'linux';

  if (ua.includes('windows') || ua.includes('win64') || ua.includes('win32')) return 'windows';
  if (ua.includes('android') || ua.includes('iphone') || ua.includes('ipad') || ua.includes('ipod')) {
    return 'other';
  }
  if (ua.includes('macintosh') || ua.includes('mac os x')) return 'macos';
  if (ua.includes('linux') || ua.includes('x11') || ua.includes('cros')) return 'linux';
  return 'other';
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '';
  if (bytes < 1024) return `${bytes} B`;
  const kib = bytes / 1024;
  if (kib < 1024) return `${kib.toFixed(1)} KiB`;
  const mib = kib / 1024;
  if (mib < 1024) return `${mib.toFixed(1)} MiB`;
  return `${(mib / 1024).toFixed(2)} GiB`;
}

export function formatReleaseDate(isoDate: string): string {
  if (!isoDate) return '';
  const date = new Date(isoDate);
  if (Number.isNaN(date.getTime())) return '';
  return new Intl.DateTimeFormat('en-US', {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
  }).format(date);
}

export function formatStarCount(count: number): string {
  return new Intl.NumberFormat('en-US').format(count);
}
