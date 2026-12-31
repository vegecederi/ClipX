import { REPO_NAME, REPO_OWNER } from './site';

export const CONTRIBUTORS_API_BASE = `https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}/contributors`;
export const CONTRIBUTORS_API_URL = `${CONTRIBUTORS_API_BASE}?per_page=100`;
export const DEFAULT_CONTRIBUTOR_ROLE = 'ClipX Contributor';

const MAX_PAGES = 10;
const DEFAULT_TIMEOUT_MS = 6000;

export interface ContributorEntry {
  username: string;
  role: string;
  githubUrl: string;
  avatarUrl: string;
  initials: string;
  contributions: number;
}

export interface RawGitHubContributor {
  login: string;
  type: string;
  html_url: string;
  avatar_url: string;
  contributions: number;
}

export interface FetchContributorsResult {
  contributors: RawGitHubContributor[] | null;
  rateLimitedUntil: number | null;
}

interface CustomCreditSpec {
  username: string;
  role: string;
}

/**
 * Core project credits preserved in deterministic order even when an account
 * has no direct commits in the repository (e.g. werbtonf's integrated engine).
 */
export const CUSTOM_CONTRIBUTORS: readonly CustomCreditSpec[] = [
  {
    username: 'vegecederi',
    role: 'ClipX & Website Development',
  },
  {
    username: 'werbtonf',
    role: 'Liquid Glass Effect',
  },
];

const ROLE_OVERRIDES: Record<string, string> = {
  vegecederi: 'ClipX & Website Development',
  werbtonf: 'Liquid Glass Effect',
  voronua1: 'Ukrainian Localization',
};

export function isTrustedGitHubProfileUrl(raw: unknown): raw is string {
  if (typeof raw !== 'string') return false;
  try {
    const url = new URL(raw);
    return (
      url.protocol === 'https:' &&
      url.hostname === 'github.com' &&
      /^\/[A-Za-z0-9-]+\/?$/.test(url.pathname)
    );
  } catch {
    return false;
  }
}

export function isTrustedAvatarUrl(raw: unknown): raw is string {
  if (typeof raw !== 'string') return false;
  try {
    const url = new URL(raw);
    return (
      url.protocol === 'https:' &&
      (url.hostname === 'avatars.githubusercontent.com' || url.hostname === 'github.com')
    );
  } catch {
    return false;
  }
}

export function isTrustedContributorsApiUrl(raw: unknown): raw is string {
  if (typeof raw !== 'string') return false;
  try {
    const url = new URL(raw);
    if (url.protocol !== 'https:' || url.hostname !== 'api.github.com') return false;
    return (
      url.pathname === `/repos/${REPO_OWNER}/${REPO_NAME}/contributors` ||
      /^\/repositories\/\d+\/contributors$/.test(url.pathname)
    );
  } catch {
    return false;
  }
}

export function isBotContributor(raw: Pick<RawGitHubContributor, 'login' | 'type'>): boolean {
  const loginLower = raw.login.toLowerCase();
  const typeLower = raw.type.toLowerCase();
  return typeLower === 'bot' || typeLower === 'anonymous' || loginLower.endsWith('[bot]');
}

export function getContributorRole(username: string): string {
  return ROLE_OVERRIDES[username.toLowerCase()] ?? DEFAULT_CONTRIBUTOR_ROLE;
}

export function getInitials(username: string): string {
  const match = username.match(/[A-Za-z0-9]/);
  return match ? match[0].toUpperCase() : '?';
}

export function sanitizeRawContributor(raw: unknown): RawGitHubContributor | null {
  if (!raw || typeof raw !== 'object') return null;
  const candidate = raw as Partial<Record<keyof RawGitHubContributor, unknown>>;
  if (typeof candidate.login !== 'string') return null;
  const login = candidate.login.trim();
  if (!login || login.length > 100) return null;

  const type = typeof candidate.type === 'string' && candidate.type.trim() ? candidate.type.trim() : 'User';
  const entry: RawGitHubContributor = {
    login,
    type,
    html_url: isTrustedGitHubProfileUrl(candidate.html_url)
      ? candidate.html_url
      : `https://github.com/${encodeURIComponent(login)}`,
    avatar_url: isTrustedAvatarUrl(candidate.avatar_url)
      ? candidate.avatar_url
      : `https://github.com/${encodeURIComponent(login)}.png`,
    contributions:
      typeof candidate.contributions === 'number' &&
      Number.isFinite(candidate.contributions) &&
      candidate.contributions >= 0
        ? Math.floor(candidate.contributions)
        : 0,
  };

  if (isBotContributor(entry)) return null;
  return entry;
}

export function parseNextLink(linkHeader: string | null): string | null {
  if (!linkHeader) return null;
  const parts = linkHeader.split(',');
  for (const part of parts) {
    const match = part.match(/<([^>]+)>[^,]*;\s*rel="?next"?/i);
    const candidate = match?.[1]?.trim();
    if (candidate && isTrustedContributorsApiUrl(candidate)) {
      return candidate;
    }
  }
  return null;
}

function parseRateLimitUntil(res: Response): number | null {
  if (res.status !== 403 && res.status !== 429) return null;

  const retryAfter = res.headers.get('Retry-After');
  if (retryAfter) {
    const seconds = Number(retryAfter);
    if (Number.isFinite(seconds) && seconds > 0) {
      return Date.now() + seconds * 1000;
    }
  }

  const remaining = res.headers.get('X-RateLimit-Remaining');
  const reset = res.headers.get('X-RateLimit-Reset');
  if (remaining === '0' && reset) {
    const epochSec = Number(reset);
    if (Number.isFinite(epochSec) && epochSec > 0) {
      return epochSec * 1000;
    }
  }

  // Fallback short cooldown when rate-limited without explicit reset header.
  return Date.now() + 5 * 60 * 1000;
}

/**
 * Fetches all paginated contributors from the public GitHub REST API without tokens.
 * Returns `contributors: null` if any page fails or hits a rate limit so callers can
 * preserve the complete cached list instead of displaying a truncated partial page.
 */
export async function fetchAllContributors(options: {
  timeoutMs?: number;
  maxPages?: number;
  userAgent?: string;
} = {}): Promise<FetchContributorsResult> {
  const timeoutMs = options.timeoutMs ?? DEFAULT_TIMEOUT_MS;
  const maxPages = options.maxPages ?? MAX_PAGES;
  const headers: Record<string, string> = {
    Accept: 'application/vnd.github+json',
  };
  if (options.userAgent) {
    headers['User-Agent'] = options.userAgent;
  }

  const byLogin = new Map<string, RawGitHubContributor>();
  const visited = new Set<string>();
  let nextUrl: string | null = `${CONTRIBUTORS_API_URL}&page=1`;
  let pagesFetched = 0;

  while (nextUrl && pagesFetched < maxPages) {
    if (visited.has(nextUrl) || !isTrustedContributorsApiUrl(nextUrl)) {
      break;
    }
    visited.add(nextUrl);
    pagesFetched += 1;

    const controller = new AbortController();
    const timer = globalThis.setTimeout(() => controller.abort(), timeoutMs);
    try {
      const res = await fetch(nextUrl, { headers, signal: controller.signal });
      if (res.status === 204) {
        return { contributors: [], rateLimitedUntil: null };
      }
      if (!res.ok) {
        return {
          contributors: null,
          rateLimitedUntil: parseRateLimitUntil(res),
        };
      }

      const payload: unknown = await res.json();
      if (!Array.isArray(payload)) {
        return { contributors: null, rateLimitedUntil: null };
      }

      for (const item of payload) {
        const clean = sanitizeRawContributor(item);
        if (!clean) continue;
        const key = clean.login.toLowerCase();
        if (!byLogin.has(key)) {
          byLogin.set(key, clean);
        }
      }

      nextUrl = parseNextLink(res.headers.get('Link'));
    } catch {
      return { contributors: null, rateLimitedUntil: null };
    } finally {
      globalThis.clearTimeout(timer);
    }
  }

  return {
    contributors: Array.from(byLogin.values()),
    rateLimitedUntil: null,
  };
}

/**
 * Merges GitHub API contributors with the pinned custom credits (`vegecederi`, `werbtonf`),
 * excluding bots, preventing duplicates case-insensitively, and applying custom role labels.
 */
export function mergeContributors(rawList: readonly RawGitHubContributor[]): ContributorEntry[] {
  const apiByLogin = new Map<string, RawGitHubContributor>();
  for (const item of rawList) {
    const clean = sanitizeRawContributor(item);
    if (!clean) continue;
    const key = clean.login.toLowerCase();
    if (!apiByLogin.has(key)) {
      apiByLogin.set(key, clean);
    }
  }

  const seen = new Set<string>();
  const result: ContributorEntry[] = [];

  for (const custom of CUSTOM_CONTRIBUTORS) {
    const key = custom.username.toLowerCase();
    seen.add(key);
    const apiEntry = apiByLogin.get(key);
    result.push({
      username: apiEntry?.login ?? custom.username,
      role: custom.role,
      githubUrl: apiEntry?.html_url ?? `https://github.com/${custom.username}`,
      avatarUrl: apiEntry?.avatar_url ?? `https://github.com/${custom.username}.png`,
      initials: getInitials(custom.username),
      contributions: apiEntry?.contributions ?? 0,
    });
  }

  const others = Array.from(apiByLogin.entries())
    .filter(([key]) => !seen.has(key))
    .map(([, entry]) => entry)
    .sort((a, b) => {
      if (b.contributions !== a.contributions) {
        return b.contributions - a.contributions;
      }
      return a.login.toLowerCase().localeCompare(b.login.toLowerCase());
    });

  for (const entry of others) {
    const key = entry.login.toLowerCase();
    if (seen.has(key)) continue;
    seen.add(key);
    result.push({
      username: entry.login,
      role: getContributorRole(entry.login),
      githubUrl: entry.html_url,
      avatarUrl: entry.avatar_url,
      initials: getInitials(entry.login),
      contributions: entry.contributions,
    });
  }

  return result;
}
