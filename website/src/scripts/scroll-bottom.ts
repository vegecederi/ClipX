function initScrollBottomButton(): void {
  const btn = document.querySelector<HTMLButtonElement>('[data-scroll-bottom]');
  if (!btn) return;

  const BOTTOM_THRESHOLD_PX = 160;
  let rafPending = false;

  const updateVisibility = (): void => {
    rafPending = false;
    const scrollBottom = window.scrollY + window.innerHeight;
    const maxBottom = document.documentElement.scrollHeight;
    const nearBottom = maxBottom - scrollBottom <= BOTTOM_THRESHOLD_PX;
    const hidden = nearBottom || maxBottom <= window.innerHeight + 8;

    btn.dataset.hidden = hidden ? 'true' : 'false';
    if (hidden) {
      btn.setAttribute('aria-hidden', 'true');
      btn.tabIndex = -1;
    } else {
      btn.removeAttribute('aria-hidden');
      btn.tabIndex = 0;
    }
  };

  const scheduleUpdate = (): void => {
    if (rafPending) return;
    rafPending = true;
    window.requestAnimationFrame(updateVisibility);
  };

  btn.addEventListener('click', () => {
    const prefersReduced =
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    window.scrollTo({
      top: document.documentElement.scrollHeight,
      behavior: prefersReduced ? 'auto' : 'smooth',
    });
  });

  updateVisibility();
  window.addEventListener('scroll', scheduleUpdate, { passive: true });
  window.addEventListener('resize', scheduleUpdate, { passive: true });
}

initScrollBottomButton();
