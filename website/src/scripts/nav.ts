type ThemeMode = 'light' | 'dark';

const THEME_STORAGE_KEY = 'clipx-theme';

function isThemeMode(value: string | null): value is ThemeMode {
  return value === 'light' || value === 'dark';
}

function getSystemTheme(): ThemeMode {
  return typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-color-scheme: dark)').matches
    ? 'dark'
    : 'light';
}

function readSavedTheme(): ThemeMode | null {
  try {
    const saved = window.localStorage.getItem(THEME_STORAGE_KEY);
    return isThemeMode(saved) ? saved : null;
  } catch {
    return null;
  }
}

function writeSavedTheme(theme: ThemeMode): void {
  try {
    window.localStorage.setItem(THEME_STORAGE_KEY, theme);
  } catch {
    // Ignore storage quota or privacy-mode errors.
  }
}

function syncToggleLabel(toggle: HTMLButtonElement, theme: ThemeMode): void {
  const nextLabel = theme === 'dark' ? 'Switch to light theme' : 'Switch to dark theme';
  toggle.setAttribute('aria-label', nextLabel);
  toggle.setAttribute('title', nextLabel);
}

function applyTheme(theme: ThemeMode, toggle?: HTMLButtonElement | null): void {
  const root = document.documentElement;
  root.dataset.theme = theme;
  root.style.colorScheme = theme;
  if (toggle) syncToggleLabel(toggle, theme);
}

function getFocusableMenuItems(menu: HTMLElement): HTMLElement[] {
  return Array.from(
    menu.querySelectorAll<HTMLElement>(
      'a[href], button:not([disabled])',
    ),
  ).filter((el) => !el.hidden);
}

function setupThemeToggle(): void {
  const toggle = document.querySelector<HTMLButtonElement>('[data-theme-toggle]');
  if (!toggle) return;

  const initialTheme = readSavedTheme() ?? getSystemTheme();
  applyTheme(initialTheme, toggle);

  toggle.addEventListener('click', () => {
    const current: ThemeMode = document.documentElement.dataset.theme === 'dark' ? 'dark' : 'light';
    const next: ThemeMode = current === 'dark' ? 'light' : 'dark';
    writeSavedTheme(next);
    applyTheme(next, toggle);
  });

  if (typeof window.matchMedia === 'function') {
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    media.addEventListener('change', () => {
      if (readSavedTheme() === null) {
        applyTheme(getSystemTheme(), toggle);
      }
    });
  }
}

function setupMobileDrawer(): void {
  const toggle = document.querySelector<HTMLButtonElement>('[data-mobile-toggle]');
  const drawer = document.querySelector<HTMLElement>('[data-mobile-drawer]');
  const navbar = toggle?.closest<HTMLElement>('.navbar');
  if (!toggle || !drawer || !navbar) return;

  const closeDrawer = (restoreFocus = false): void => {
    if (drawer.hidden) return;
    drawer.hidden = true;
    toggle.setAttribute('aria-expanded', 'false');
    if (restoreFocus) toggle.focus();
  };

  toggle.addEventListener('click', () => {
    const nextHidden = !drawer.hidden;
    drawer.hidden = nextHidden;
    toggle.setAttribute('aria-expanded', String(!nextHidden));
  });

  drawer.addEventListener('click', (event) => {
    const target = event.target as HTMLElement | null;
    if (target?.closest('a[href]')) {
      closeDrawer(false);
    }
  });

  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && !drawer.hidden) {
      closeDrawer(true);
    }
  });

  document.addEventListener('click', (event) => {
    if (!drawer.hidden && !navbar.contains(event.target as Node)) {
      closeDrawer(false);
    }
  });

  if (typeof window.matchMedia === 'function') {
    const desktopMq = window.matchMedia('(min-width: 961px)');
    desktopMq.addEventListener('change', (e) => {
      if (e.matches) closeDrawer(false);
    });
  }
}

function setupDownloadDropdown(): void {
  const split = document.querySelector<HTMLElement>('[data-download-split]');
  const trigger = split?.querySelector<HTMLButtonElement>('[data-download-menu-trigger]');
  const menu = split?.querySelector<HTMLElement>('[data-download-menu]');
  if (!split || !trigger || !menu) return;

  const closeMenu = (restoreFocus = false): void => {
    if (menu.hidden) return;
    menu.hidden = true;
    trigger.setAttribute('aria-expanded', 'false');
    if (restoreFocus) trigger.focus();
  };

  const openMenu = (focusFirst = false): void => {
    menu.hidden = false;
    trigger.setAttribute('aria-expanded', 'true');
    if (focusFirst) {
      const items = getFocusableMenuItems(menu);
      items[0]?.focus();
    }
  };

  trigger.addEventListener('click', () => {
    if (menu.hidden) {
      openMenu(false);
    } else {
      closeMenu(false);
    }
  });

  trigger.addEventListener('keydown', (event) => {
    if (event.key === 'ArrowDown' || event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      openMenu(true);
    } else if (event.key === 'Escape') {
      closeMenu(false);
    }
  });

  menu.addEventListener('keydown', (event) => {
    const items = getFocusableMenuItems(menu);
    if (items.length === 0) return;
    const index = items.indexOf(document.activeElement as HTMLElement);

    if (event.key === 'Escape') {
      event.preventDefault();
      closeMenu(true);
    } else if (event.key === 'ArrowDown') {
      event.preventDefault();
      items[(index + 1) % items.length]?.focus();
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      items[(index - 1 + items.length) % items.length]?.focus();
    } else if (event.key === 'Home') {
      event.preventDefault();
      items[0]?.focus();
    } else if (event.key === 'End') {
      event.preventDefault();
      items[items.length - 1]?.focus();
    } else if (event.key === 'Tab') {
      closeMenu(false);
    }
  });

  menu.addEventListener('click', (event) => {
    const target = event.target as HTMLElement | null;
    if (target?.closest('a[href]')) {
      closeMenu(false);
    }
  });

  document.addEventListener('click', (event) => {
    if (!split.contains(event.target as Node)) {
      closeMenu(false);
    }
  });
}

function setupScrollDock(): void {
  const header = document.querySelector<HTMLElement>('[data-site-header]');
  if (!header) return;

  const ENTER_DOCK_Y = 36;
  const EXIT_DOCK_Y = 10;
  let isDocked = header.dataset.scrolled === 'true';
  let rafPending = false;

  const updateDockState = (): void => {
    rafPending = false;
    const scrollY = window.scrollY;
    if (!isDocked && scrollY >= ENTER_DOCK_Y) {
      isDocked = true;
      header.dataset.scrolled = 'true';
    } else if (isDocked && scrollY <= EXIT_DOCK_Y) {
      isDocked = false;
      header.dataset.scrolled = 'false';
    }
  };

  const scheduleUpdate = (): void => {
    if (rafPending) return;
    rafPending = true;
    window.requestAnimationFrame(updateDockState);
  };

  updateDockState();
  window.addEventListener('scroll', scheduleUpdate, { passive: true });
  window.addEventListener('resize', scheduleUpdate, { passive: true });
}

setupScrollDock();
setupThemeToggle();
setupMobileDrawer();
setupDownloadDropdown();
