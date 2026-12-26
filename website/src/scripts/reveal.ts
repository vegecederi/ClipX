function initTechSectionReveal(): void {
  const sections = document.querySelectorAll<HTMLElement>('[data-tech-section]');
  if (sections.length === 0) return;

  const prefersReduced =
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  const canAnimate =
    !prefersReduced &&
    document.documentElement.classList.contains('motion-ready') &&
    typeof IntersectionObserver === 'function';

  if (!canAnimate) {
    for (const section of Array.from(sections)) {
      section.dataset.revealed = 'true';
    }
    return;
  }

  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        const target = entry.target as HTMLElement;
        target.dataset.revealed = 'true';
        observer.unobserve(target);
      }
    },
    {
      threshold: 0.12,
      rootMargin: '0px 0px -32px 0px',
    },
  );

  for (const section of Array.from(sections)) {
    if (section.dataset.revealed === 'true') continue;
    observer.observe(section);
  }
}

initTechSectionReveal();
