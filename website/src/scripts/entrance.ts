import { runTypewriterSequence } from './typewriter';

function initPageEntrances(): void {
  const hero = document.querySelector<HTMLElement>('[data-hero-section]');
  if (hero) {
    runTypewriterSequence(hero, () => {
      hero.dataset.entrance = 'done';
    });
  }

  const groups = document.querySelectorAll<HTMLElement>('[data-tw-group]');
  for (const group of Array.from(groups)) {
    if (group === hero) continue;
    runTypewriterSequence(group);
  }
}

initPageEntrances();
