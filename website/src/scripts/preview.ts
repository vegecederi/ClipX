const BASE_RX = 2.6;
const BASE_RY = -6.8;
const MAX_DELTA_RX = 5.2;
const MAX_DELTA_RY = 7.2;
const SHADOW_BASE_X = 18;
const SHADOW_BASE_Y = 22;
const SHADOW_FACTOR_X = -2.4;
const SHADOW_FACTOR_Y = 2.1;
const DAMPING = 0.14;
const EPSILON = 0.02;

function getInitialPreviewTheme(showcase: HTMLElement): string {
  const validIds = new Set(
    Array.from(showcase.querySelectorAll<HTMLButtonElement>('[data-preview-select]'))
      .map((btn) => btn.dataset.previewSelect ?? '')
      .filter(Boolean),
  );

  const initialHint = document.documentElement.dataset.previewInit ?? document.documentElement.dataset.theme;
  if (initialHint && validIds.has(initialHint)) {
    return initialHint;
  }
  const first = validIds.values().next().value;
  return first ?? 'light';
}

const REVEAL_DURATION_MS = 500;
const REVEAL_EASING = 'cubic-bezier(0.22, 1, 0.36, 1)';

function prefersReducedMotion(): boolean {
  return (
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

function setActivePreview(
  showcase: HTMLElement,
  themeId: string,
  options?: { sourceButton?: HTMLElement | null; animate?: boolean; state?: { activeId: string; anim: Animation | null } },
): void {
  const images = Array.from(showcase.querySelectorAll<HTMLImageElement>('.preview-img[data-theme-id]'));
  const buttons = Array.from(showcase.querySelectorAll<HTMLButtonElement>('[data-preview-select]'));
  const layers = showcase.querySelector<HTMLElement>('[data-preview-layers]');
  const nextImg = images.find((img) => img.dataset.themeId === themeId);
  if (!nextImg) return;

  const state = options?.state;
  const prevId = state?.activeId ?? showcase.dataset.previewTheme ?? '';
  if (options?.animate && prevId === themeId) return;

  showcase.dataset.previewTheme = themeId;

  for (const btn of buttons) {
    const isSelected = btn.dataset.previewSelect === themeId;
    btn.setAttribute('aria-checked', String(isSelected));
    btn.tabIndex = isSelected ? 0 : -1;
  }

  const commitInstant = (): void => {
    if (state?.anim) {
      state.anim.cancel();
      state.anim = null;
    }
    for (const img of images) {
      const isMatch = img === nextImg;
      img.style.clipPath = '';
      img.dataset.layer = isMatch ? 'over' : '';
      img.dataset.active = isMatch ? 'true' : 'false';
      if (isMatch) img.removeAttribute('aria-hidden');
      else img.setAttribute('aria-hidden', 'true');
    }
    if (state) state.activeId = themeId;
    window.dispatchEvent(new CustomEvent('clipx:preview-transform'));
  };

  if (!options?.animate || !prevId || !layers || prefersReducedMotion() || typeof nextImg.animate !== 'function') {
    commitInstant();
    return;
  }

  const prevImg = images.find((img) => img.dataset.themeId === prevId);
  if (!prevImg || prevImg === nextImg) {
    commitInstant();
    return;
  }

  // Cancel any in-flight reveal cleanly while keeping the previously active image underneath
  // so rapid switches remain continuous without flashes or empty frames.
  if (state?.anim) {
    state.anim.cancel();
    state.anim = null;
  }

  for (const img of images) {
    img.style.clipPath = '';
    if (img === prevImg) {
      img.dataset.layer = 'under';
      img.dataset.active = 'false';
      img.setAttribute('aria-hidden', 'true');
    } else if (img === nextImg) {
      img.dataset.layer = 'over';
      img.dataset.active = 'true';
      img.removeAttribute('aria-hidden');
    } else {
      img.dataset.layer = '';
      img.dataset.active = 'false';
      img.setAttribute('aria-hidden', 'true');
    }
  }

  const layersRect = layers.getBoundingClientRect();
  const w = layers.offsetWidth || layersRect.width;
  const h = layers.offsetHeight || layersRect.height;
  const triggerBtn =
    options.sourceButton ?? buttons.find((btn) => btn.dataset.previewSelect === themeId) ?? null;

  let ox = w * 0.5;
  let oy = h;
  if (triggerBtn && layersRect.width > 0 && layersRect.height > 0) {
    const btnRect = triggerBtn.getBoundingClientRect();
    const scaleX = w / layersRect.width;
    const scaleY = h / layersRect.height;
    ox = Math.max(0, Math.min(w, (btnRect.left + btnRect.width * 0.5 - layersRect.left) * scaleX));
    oy = Math.max(0, Math.min(h, (btnRect.top + btnRect.height * 0.5 - layersRect.top) * scaleY));
  }

  const maxR = Math.ceil(Math.hypot(Math.max(ox, w - ox), Math.max(oy, h - oy))) + 2;
  const origin = `${ox.toFixed(1)}px ${oy.toFixed(1)}px`;
  const anim = nextImg.animate(
    [
      { clipPath: `circle(0px at ${origin})` },
      { clipPath: `circle(${maxR}px at ${origin})` },
    ],
    {
      duration: REVEAL_DURATION_MS,
      easing: REVEAL_EASING,
      fill: 'forwards',
    },
  );

  if (state) {
    state.activeId = themeId;
    state.anim = anim;
  }
  window.dispatchEvent(new CustomEvent('clipx:preview-transform'));

  anim.onfinish = () => {
    if (state && state.anim !== anim) return;
    commitInstant();
  };
}

function setupThemeShowcase(showcase: HTMLElement): void {
  const controls = showcase.querySelector<HTMLElement>('[data-preview-controls]');
  const buttons = Array.from(showcase.querySelectorAll<HTMLButtonElement>('[data-preview-select]'));
  if (!controls || buttons.length === 0) return;

  // Match the website theme strictly on initial load; remain independent afterward.
  const initialTheme = getInitialPreviewTheme(showcase);
  const state: { activeId: string; anim: Animation | null } = { activeId: '', anim: null };
  setActivePreview(showcase, initialTheme, { animate: false, state });

  controls.addEventListener('click', (event) => {
    const target = event.target as HTMLElement | null;
    const btn = target?.closest<HTMLButtonElement>('[data-preview-select]');
    const themeId = btn?.dataset.previewSelect;
    if (themeId) {
      setActivePreview(showcase, themeId, { sourceButton: btn, animate: true, state });
    }
  });

  controls.addEventListener('keydown', (event) => {
    const currentIndex = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (currentIndex < 0) return;

    let nextIndex = -1;
    if (event.key === 'ArrowRight' || event.key === 'ArrowDown') {
      nextIndex = (currentIndex + 1) % buttons.length;
    } else if (event.key === 'ArrowLeft' || event.key === 'ArrowUp') {
      nextIndex = (currentIndex - 1 + buttons.length) % buttons.length;
    } else if (event.key === 'Home') {
      nextIndex = 0;
    } else if (event.key === 'End') {
      nextIndex = buttons.length - 1;
    }

    if (nextIndex >= 0) {
      event.preventDefault();
      const nextBtn = buttons[nextIndex];
      const nextTheme = nextBtn?.dataset.previewSelect;
      if (nextBtn && nextTheme) {
        setActivePreview(showcase, nextTheme, { sourceButton: nextBtn, animate: true, state });
        nextBtn.focus();
      }
    }
  });
}

function setup3DPreviewTilt(showcase: HTMLElement): void {
  const stage = showcase.querySelector<HTMLElement>('[data-preview-stage]');
  const tilt = showcase.querySelector<HTMLElement>('[data-preview-tilt]');
  if (!stage || !tilt) return;

  const isTouchOnly =
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(pointer: coarse)').matches &&
    !window.matchMedia('(any-pointer: fine)').matches;
  const smallScreenMq =
    typeof window.matchMedia === 'function'
      ? window.matchMedia('(max-width: 600px)')
      : null;
  const reducedMotionMq =
    typeof window.matchMedia === 'function'
      ? window.matchMedia('(prefers-reduced-motion: reduce)')
      : null;

  let currentRx = BASE_RX;
  let currentRy = BASE_RY;
  let targetRx = BASE_RX;
  let targetRy = BASE_RY;
  let rafId: number | null = null;

  const applyTransform = (rx: number, ry: number): void => {
    const sx = SHADOW_BASE_X + (ry - BASE_RY) * SHADOW_FACTOR_X;
    const sy = SHADOW_BASE_Y + (rx - BASE_RX) * SHADOW_FACTOR_Y;
    tilt.style.setProperty('--rx', `${rx.toFixed(3)}deg`);
    tilt.style.setProperty('--ry', `${ry.toFixed(3)}deg`);
    tilt.style.setProperty('--shadow-x', `${sx.toFixed(2)}px`);
    tilt.style.setProperty('--shadow-y', `${sy.toFixed(2)}px`);
    window.dispatchEvent(new CustomEvent('clipx:preview-transform'));
  };

  const resetImmediate = (): void => {
    if (rafId !== null) {
      window.cancelAnimationFrame(rafId);
      rafId = null;
    }
    currentRx = BASE_RX;
    currentRy = BASE_RY;
    targetRx = BASE_RX;
    targetRy = BASE_RY;
    tilt.style.removeProperty('--rx');
    tilt.style.removeProperty('--ry');
    tilt.style.removeProperty('--shadow-x');
    tilt.style.removeProperty('--shadow-y');
    window.dispatchEvent(new CustomEvent('clipx:preview-transform'));
  };

  const step = (): void => {
    const dRx = targetRx - currentRx;
    const dRy = targetRy - currentRy;

    if (Math.abs(dRx) <= EPSILON && Math.abs(dRy) <= EPSILON) {
      currentRx = targetRx;
      currentRy = targetRy;
      applyTransform(currentRx, currentRy);
      rafId = null;
      return;
    }

    currentRx += dRx * DAMPING;
    currentRy += dRy * DAMPING;
    applyTransform(currentRx, currentRy);
    rafId = window.requestAnimationFrame(step);
  };

  const startLoop = (): void => {
    if (rafId === null) {
      rafId = window.requestAnimationFrame(step);
    }
  };

  if (isTouchOnly || smallScreenMq?.matches || reducedMotionMq?.matches) {
    return;
  }

  const onPointerMove = (event: PointerEvent): void => {
    if (event.pointerType === 'touch' || smallScreenMq?.matches || reducedMotionMq?.matches) return;
    const rect = stage.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;

    const nx = Math.max(-1, Math.min(1, ((event.clientX - rect.left) / rect.width) * 2 - 1));
    const ny = Math.max(-1, Math.min(1, ((event.clientY - rect.top) / rect.height) * 2 - 1));

    targetRx = BASE_RX - ny * MAX_DELTA_RX;
    targetRy = BASE_RY + nx * MAX_DELTA_RY;
    startLoop();
  };

  const onPointerLeave = (): void => {
    if (reducedMotionMq?.matches) return;
    targetRx = BASE_RX;
    targetRy = BASE_RY;
    startLoop();
  };

  stage.addEventListener('pointermove', onPointerMove, { passive: true });
  stage.addEventListener('pointerleave', onPointerLeave, { passive: true });

  smallScreenMq?.addEventListener('change', (event) => {
    if (event.matches) {
      resetImmediate();
    }
  });

  reducedMotionMq?.addEventListener('change', (event) => {
    if (event.matches) {
      resetImmediate();
    }
  });
}

function initPreviewShowcase(): void {
  const showcase = document.querySelector<HTMLElement>('[data-preview-showcase]');
  if (!showcase) return;
  setupThemeShowcase(showcase);
  setup3DPreviewTilt(showcase);
}

initPreviewShowcase();
