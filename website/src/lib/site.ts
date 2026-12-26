export const SITE_TITLE = 'ClipX';
export const SITE_TAGLINE = 'Download, convert and compress media with simplicity.';
export const SITE_DESCRIPTION =
  'ClipX is a free, open-source desktop media download manager, converter, and compressor for Windows and Linux.';

export const REPO_OWNER = 'vegecederi';
export const REPO_NAME = 'ClipX';
export const REPO_URL = `https://github.com/${REPO_OWNER}/${REPO_NAME}`;
export const REPO_STARS_URL = `${REPO_URL}/stargazers`;
export const RELEASES_URL = `${REPO_URL}/releases`;
export const LATEST_RELEASE_URL = `${REPO_URL}/releases/latest`;
export const ISSUES_URL = `${REPO_URL}/issues`;
export const LICENSE_URL = `${REPO_URL}/blob/main/LICENSE`;
export const SECURITY_DOC_URL = `${REPO_URL}/blob/main/docs/security/release-security.md`;
export const THIRD_PARTY_URL = `${REPO_URL}/blob/main/THIRD_PARTY_LICENSES.txt`;
export const DOCS_URL = `${REPO_URL}#getting-started`;
export const ABOUT_URL = `${REPO_URL}#project--credits`;
export const RUSTYARD_URL = 'https://rustyard.store/apps/clipx/';

/**
 * Joins a site-relative path with Astro's configured BASE_URL so every page,
 * anchor, font, and asset resolves accurately under /ClipX/ on GitHub Pages.
 */
export function withBase(path: string): string {
  const rawBase = import.meta.env.BASE_URL || '/';
  const base = rawBase.endsWith('/') ? rawBase : `${rawBase}/`;
  const trimmed = path.startsWith('/') ? path.slice(1) : path;
  if (!trimmed) {
    return base;
  }
  if (trimmed.startsWith('#')) {
    return `${base}${trimmed}`;
  }
  return `${base}${trimmed}`;
}

export interface NavItem {
  id: 'home' | 'download' | 'features' | 'about' | 'credits';
  label: string;
  href: string;
  external?: boolean;
  externalLabel?: string;
}

export function getNavItems(): NavItem[] {
  return [
    { id: 'home', label: 'Home', href: withBase('/') },
    { id: 'download', label: 'Download', href: withBase('/download/') },
    { id: 'features', label: 'Features', href: withBase('/features/') },
    { id: 'about', label: 'About', href: withBase('/about/') },
    { id: 'credits', label: 'Credits', href: withBase('/credits/') },
  ];
}
