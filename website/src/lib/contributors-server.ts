import fs from 'node:fs';
import path from 'node:path';
import {
  CONTRIBUTORS_API_URL,
  fetchAllContributors,
  mergeContributors,
  sanitizeRawContributor,
  type ContributorEntry,
  type RawGitHubContributor,
} from './contributors';

interface ContributorsCache {
  fetchedAt: string;
  source: string;
  contributors: RawGitHubContributor[];
}

const CACHE_PATH = path.resolve(process.cwd(), 'src/data/contributors-cache.json');
const CACHE_TTL_MS = 60 * 60 * 1000;

function readCache(): ContributorsCache | null {
  try {
    if (!fs.existsSync(CACHE_PATH)) return null;
    const raw = JSON.parse(fs.readFileSync(CACHE_PATH, 'utf8')) as Partial<ContributorsCache>;
    if (!raw || !Array.isArray(raw.contributors)) return null;
    const contributors = raw.contributors
      .map(sanitizeRawContributor)
      .filter((item): item is RawGitHubContributor => item !== null);
    return {
      fetchedAt: typeof raw.fetchedAt === 'string' ? raw.fetchedAt : '',
      source: typeof raw.source === 'string' ? raw.source : CONTRIBUTORS_API_URL,
      contributors,
    };
  } catch {
    return null;
  }
}

function writeCache(contributors: RawGitHubContributor[]): void {
  try {
    const payload: ContributorsCache = {
      fetchedAt: new Date().toISOString(),
      source: CONTRIBUTORS_API_URL,
      contributors,
    };
    fs.mkdirSync(path.dirname(CACHE_PATH), { recursive: true });
    fs.writeFileSync(CACHE_PATH, `${JSON.stringify(payload, null, 2)}\n`, 'utf8');
  } catch {
    // Ignore write failures in read-only build environments.
  }
}

/**
 * Fetches repository contributors at build/SSR time, persisting the last valid
 * response to `src/data/contributors-cache.json` and falling back to it (or the
 * pinned custom credits) when the public API is unavailable or rate-limited.
 */
export async function loadRepoContributors(): Promise<ContributorEntry[]> {
  const cached = readCache();
  const cacheAge = cached?.fetchedAt
    ? Date.now() - Date.parse(cached.fetchedAt)
    : Number.POSITIVE_INFINITY;
  const isDev = import.meta.env.DEV;

  // Reuse recent cache during local dev HMR so repeated reloads never burn API quota.
  if (isDev && cached && Number.isFinite(cacheAge) && cacheAge >= 0 && cacheAge < CACHE_TTL_MS) {
    return mergeContributors(cached.contributors);
  }

  const res = await fetchAllContributors({
    timeoutMs: 5000,
    userAgent: 'clipx-website-build',
  });

  if (res.contributors !== null) {
    writeCache(res.contributors);
    return mergeContributors(res.contributors);
  }

  return mergeContributors(cached?.contributors ?? []);
}
