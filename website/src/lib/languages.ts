import fs from 'node:fs';
import path from 'node:path';
import { REPO_OWNER, REPO_NAME } from './site';

export interface LanguageEntry {
  name: string;
  bytes: number;
  percentage: number;
  label: string;
  color: string;
  isPrimary: boolean;
}

interface LanguagesCache {
  fetchedAt: string;
  source: string;
  languages: Record<string, number>;
}

const LANGUAGES_API_URL = `https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}/languages`;
const CACHE_PATH = path.resolve(process.cwd(), 'src/data/languages-cache.json');
const CACHE_TTL_MS = 60 * 60 * 1000;

// Official GitHub Linguist palette
const LINGUIST_COLORS: Record<string, string> = {
  Rust: '#dea584',
  Fluent: '#ffcc33',
  Python: '#3572A5',
  Shell: '#89e051',
  'Inno Setup': '#264b99',
  TypeScript: '#3178c6',
  CSS: '#663399',
  Astro: '#ff5a03',
  HTML: '#e34c26',
  JavaScript: '#f1e05a',
};

function readCache(): LanguagesCache | null {
  try {
    if (!fs.existsSync(CACHE_PATH)) return null;
    const raw = JSON.parse(fs.readFileSync(CACHE_PATH, 'utf8')) as Partial<LanguagesCache>;
    if (!raw || typeof raw.languages !== 'object' || raw.languages === null) return null;
    return {
      fetchedAt: typeof raw.fetchedAt === 'string' ? raw.fetchedAt : '',
      source: typeof raw.source === 'string' ? raw.source : LANGUAGES_API_URL,
      languages: raw.languages,
    };
  } catch {
    return null;
  }
}

function writeCache(languages: Record<string, number>): void {
  try {
    const payload: LanguagesCache = {
      fetchedAt: new Date().toISOString(),
      source: LANGUAGES_API_URL,
      languages,
    };
    fs.mkdirSync(path.dirname(CACHE_PATH), { recursive: true });
    fs.writeFileSync(CACHE_PATH, `${JSON.stringify(payload, null, 2)}\n`, 'utf8');
  } catch {
    // Ignore write failures in read-only build environments.
  }
}

function isValidLanguagesMap(value: unknown): value is Record<string, number> {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false;
  const entries = Object.entries(value as Record<string, unknown>);
  return (
    entries.length > 0 &&
    entries.every(([k, v]) => typeof k === 'string' && typeof v === 'number' && Number.isFinite(v) && v > 0)
  );
}

function formatEntries(languages: Record<string, number>): LanguageEntry[] {
  const sorted = Object.entries(languages)
    .filter(([, bytes]) => Number.isFinite(bytes) && bytes > 0)
    .sort((a, b) => b[1] - a[1]);

  const total = sorted.reduce((sum, [, bytes]) => sum + bytes, 0);
  if (total <= 0) return [];

  return sorted.map(([name, bytes], index) => {
    const pct = (bytes / total) * 100;
    const label = pct < 0.1 ? '<0.1%' : `${pct.toFixed(1)}%`;
    return {
      name,
      bytes,
      percentage: pct,
      label,
      color: LINGUIST_COLORS[name] ?? '#8b949e',
      isPrimary: index === 0,
    };
  });
}

/**
 * Fetches repository language stats from the GitHub REST API at build/SSR time only,
 * persisting the last valid response to `src/data/languages-cache.json` and falling back
 * to it if the API is unreachable or rate-limited. Zero runtime requests from browsers.
 */
export async function loadRepoLanguages(): Promise<LanguageEntry[]> {
  const cached = readCache();
  const cacheAge = cached?.fetchedAt ? Date.now() - Date.parse(cached.fetchedAt) : Number.POSITIVE_INFINITY;
  const isDev = import.meta.env.DEV;

  // Reuse recent cache during local dev HMR so repeated reloads never hit rate limits.
  if (isDev && cached && Number.isFinite(cacheAge) && cacheAge >= 0 && cacheAge < CACHE_TTL_MS) {
    return formatEntries(cached.languages);
  }

  try {
    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 4500);
    const res = await fetch(LANGUAGES_API_URL, {
      headers: {
        Accept: 'application/vnd.github+json',
        'User-Agent': 'clipx-website-build',
      },
      signal: controller.signal,
    });
    clearTimeout(timer);

    if (res.ok) {
      const data: unknown = await res.json();
      if (isValidLanguagesMap(data)) {
        writeCache(data);
        return formatEntries(data);
      }
    }
  } catch {
    // Fall through to cached real API response.
  }

  return cached ? formatEntries(cached.languages) : [];
}
