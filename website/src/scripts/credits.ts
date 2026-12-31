import {
  fetchAllContributors,
  mergeContributors,
  sanitizeRawContributor,
  type ContributorEntry,
  type RawGitHubContributor,
} from '../lib/contributors';

const CACHE_KEY = 'clipx-site:contributors:v1';
const CACHE_TTL_MS = 15 * 60 * 1000;

interface ClientContributorsCache {
  fetchedAt: number;
  cooldownUntil: number;
  contributors: RawGitHubContributor[];
}

function readClientCache(): ClientContributorsCache | null {
  try {
    const raw = window.localStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<ClientContributorsCache>;
    if (typeof parsed.fetchedAt !== 'number' || !Number.isFinite(parsed.fetchedAt)) return null;
    if (!Array.isArray(parsed.contributors)) return null;
    const contributors = parsed.contributors
      .map(sanitizeRawContributor)
      .filter((item): item is RawGitHubContributor => item !== null);
    return {
      fetchedAt: parsed.fetchedAt,
      cooldownUntil:
        typeof parsed.cooldownUntil === 'number' && Number.isFinite(parsed.cooldownUntil)
          ? parsed.cooldownUntil
          : 0,
      contributors,
    };
  } catch {
    return null;
  }
}

function writeClientCache(cache: ClientContributorsCache): void {
  try {
    window.localStorage.setItem(CACHE_KEY, JSON.stringify(cache));
  } catch {
    // Ignore storage quota or privacy-mode errors.
  }
}

function bindAvatarFallback(img: HTMLImageElement): void {
  if (img.dataset.fallbackBound === 'true') return;
  img.dataset.fallbackBound = 'true';

  const markFailed = (): void => {
    img.dataset.failed = 'true';
    img.setAttribute('aria-hidden', 'true');
  };

  if (img.complete && img.naturalWidth === 0) {
    markFailed();
  } else {
    img.addEventListener('error', markFailed, { once: true });
  }
}

function createContributorRow(
  person: ContributorEntry,
  index: number,
  iconTemplate: HTMLTemplateElement | null,
): HTMLLIElement {
  const li = document.createElement('li');
  li.className = 'credit-row';
  li.dataset.creditUsername = person.username;
  li.style.setProperty('--credit-delay', `${Math.min(index, 8) * 80}ms`);

  const avatarWrap = document.createElement('div');
  avatarWrap.className = 'credit-avatar-wrap';

  const fallback = document.createElement('span');
  fallback.className = 'credit-avatar-fallback';
  fallback.setAttribute('aria-hidden', 'true');
  fallback.textContent = person.initials;

  const img = document.createElement('img');
  img.className = 'credit-avatar';
  img.src = person.avatarUrl;
  img.alt = `${person.username}'s GitHub avatar`;
  img.width = 56;
  img.height = 56;
  img.loading = index < 6 ? 'eager' : 'lazy';
  img.decoding = 'async';
  img.dataset.creditAvatar = '';
  bindAvatarFallback(img);

  avatarWrap.append(fallback, img);

  const body = document.createElement('div');
  body.className = 'credit-body';

  const link = document.createElement('a');
  link.className = 'credit-name';
  link.href = person.githubUrl;
  link.target = '_blank';
  link.rel = 'noopener noreferrer';

  const nameSpan = document.createElement('span');
  nameSpan.textContent = person.username;
  link.append(nameSpan);

  const iconNode = iconTemplate?.content.firstElementChild?.cloneNode(true);
  if (iconNode) {
    link.append(iconNode);
  }

  const role = document.createElement('p');
  role.className = 'credit-role';
  role.textContent = person.role;

  body.append(link, role);
  li.append(avatarWrap, body);
  return li;
}

/**
 * Reconciles the rendered contributor list against fresh API data without replacing
 * unchanged rows, preserving existing materialization animations and preventing duplicates.
 */
function reconcileContributorList(
  list: HTMLUListElement,
  contributors: ContributorEntry[],
  iconTemplate: HTMLTemplateElement | null,
): void {
  const existingByKey = new Map<string, HTMLLIElement>();
  for (const row of Array.from(list.querySelectorAll<HTMLLIElement>('.credit-row'))) {
    const key = (
      row.dataset.creditUsername ??
      row.querySelector<HTMLElement>('.credit-name span')?.textContent ??
      ''
    )
      .trim()
      .toLowerCase();
    if (!key) continue;
    if (existingByKey.has(key)) {
      row.remove();
      continue;
    }
    existingByKey.set(key, row);
  }

  let appendIndex = existingByKey.size;
  for (const person of contributors) {
    const key = person.username.toLowerCase();
    const existing = existingByKey.get(key);
    if (existing) {
      const link = existing.querySelector<HTMLAnchorElement>('.credit-name');
      if (link && link.getAttribute('href') !== person.githubUrl) {
        link.href = person.githubUrl;
      }
      const nameSpan = existing.querySelector<HTMLElement>('.credit-name span');
      if (nameSpan && nameSpan.textContent !== person.username) {
        nameSpan.textContent = person.username;
      }
      const roleEl = existing.querySelector<HTMLElement>('.credit-role');
      if (roleEl && roleEl.textContent !== person.role) {
        roleEl.textContent = person.role;
      }
      const img = existing.querySelector<HTMLImageElement>('[data-credit-avatar]');
      if (img && img.getAttribute('src') !== person.avatarUrl && img.dataset.failed === 'true') {
        delete img.dataset.failed;
        img.removeAttribute('aria-hidden');
        img.src = person.avatarUrl;
        img.dataset.fallbackBound = '';
        bindAvatarFallback(img);
      }
      continue;
    }

    const row = createContributorRow(person, appendIndex, iconTemplate);
    list.append(row);
    existingByKey.set(key, row);
    appendIndex += 1;
  }
}

async function initCredits(): Promise<void> {
  const list = document.querySelector<HTMLUListElement>('[data-credits-list]');
  if (!list) return;

  const iconTemplate = document.querySelector<HTMLTemplateElement>('[data-credit-external-icon]');
  for (const img of Array.from(list.querySelectorAll<HTMLImageElement>('[data-credit-avatar]'))) {
    bindAvatarFallback(img);
  }

  const now = Date.now();
  const cached = readClientCache();
  if (cached && cached.contributors.length > 0) {
    reconcileContributorList(list, mergeContributors(cached.contributors), iconTemplate);
    if (now - cached.fetchedAt < CACHE_TTL_MS || now < cached.cooldownUntil) {
      return;
    }
  } else if (cached && now < cached.cooldownUntil) {
    return;
  }

  const res = await fetchAllContributors({ timeoutMs: 6000 });
  if (res.contributors !== null) {
    writeClientCache({
      fetchedAt: Date.now(),
      cooldownUntil: 0,
      contributors: res.contributors,
    });
    reconcileContributorList(list, mergeContributors(res.contributors), iconTemplate);
  } else if (res.rateLimitedUntil !== null) {
    writeClientCache({
      fetchedAt: cached?.fetchedAt ?? 0,
      cooldownUntil: res.rateLimitedUntil,
      contributors: cached?.contributors ?? [],
    });
  }
}

void initCredits();
