interface TwSegment {
  kind: 'text' | 'element';
  tag?: string;
  className?: string;
  text: string;
}

interface TypewriterStep {
  block: HTMLElement;
  source: HTMLElement;
  liveEl: HTMLElement;
  segments: TwSegment[];
  totalLength: number;
  charDelayMs: number;
  pauseAfterMs: number;
}

function collectSegments(source: HTMLElement): TwSegment[] {
  const raw: TwSegment[] = [];

  for (const node of Array.from(source.childNodes)) {
    if (node.nodeType === Node.TEXT_NODE) {
      const normalized = (node.nodeValue ?? '').replace(/\s+/g, ' ');
      if (normalized) {
        raw.push({ kind: 'text', text: normalized });
      }
    } else if (node.nodeType === Node.ELEMENT_NODE) {
      const el = node as HTMLElement;
      const normalized = (el.textContent ?? '').replace(/\s+/g, ' ');
      if (normalized) {
        raw.push({
          kind: 'element',
          tag: el.tagName.toLowerCase(),
          className: el.className,
          text: normalized,
        });
      }
    }
  }

  if (raw.length > 0 && raw[0].kind === 'text') {
    raw[0].text = raw[0].text.replace(/^ +/, '');
  }
  if (raw.length > 0 && raw[raw.length - 1].kind === 'text') {
    raw[raw.length - 1].text = raw[raw.length - 1].text.replace(/ +$/, '');
  }

  return raw.filter((seg) => seg.text.length > 0);
}

function renderTypedCount(
  liveEl: HTMLElement,
  segments: TwSegment[],
  count: number,
  cursor: HTMLElement,
): void {
  const frag = document.createDocumentFragment();
  let remaining = count;

  for (const seg of segments) {
    if (remaining <= 0) break;
    const slice = seg.text.slice(0, remaining);
    remaining -= slice.length;

    if (seg.kind === 'element' && seg.tag) {
      const el = document.createElement(seg.tag);
      if (seg.className) el.className = seg.className;
      el.textContent = slice;
      frag.appendChild(el);
    } else {
      frag.appendChild(document.createTextNode(slice));
    }
  }

  frag.appendChild(cursor);
  liveEl.replaceChildren(frag);
}

function createCursorElement(): HTMLElement {
  const cursor = document.createElement('span');
  cursor.className = 'tw-cursor';
  cursor.setAttribute('aria-hidden', 'true');
  return cursor;
}

function attachPersistentCursor(source: HTMLElement, cursor: HTMLElement, blink: boolean): void {
  cursor.dataset.blinking = blink ? 'true' : 'false';
  source.after(cursor);
}

/**
 * Runs a sequential title -> subtitle typewriter animation inside `group` at most once
 * per page entry. Preserves inline elements (such as <code>), reserves final layout
 * dimensions via `.tw-reserve` for zero CLS, and keeps the cursor blinking via CSS after
 * completion (static under `prefers-reduced-motion`).
 */
export function runTypewriterSequence(group: HTMLElement, onComplete?: () => void): void {
  if (group.dataset.twState === 'running' || group.dataset.twState === 'done') {
    return;
  }

  const titleDelay = Number(group.dataset.twTitleDelay);
  const subtitleDelay = Number(group.dataset.twSubtitleDelay);
  const titleCharDelayMs = Number.isFinite(titleDelay) && titleDelay > 0 ? titleDelay : 52;
  const subtitleCharDelayMs =
    Number.isFinite(subtitleDelay) && subtitleDelay > 0 ? subtitleDelay : 14;

  const titleBlock = group.querySelector<HTMLElement>('[data-tw-block="title"]');
  const subtitleBlock = group.querySelector<HTMLElement>('[data-tw-block="subtitle"]');
  const steps: TypewriterStep[] = [];

  for (const [block, charDelayMs, pauseAfterMs] of [
    [titleBlock, titleCharDelayMs, 110],
    [subtitleBlock, subtitleCharDelayMs, 240],
  ] as const) {
    if (!block) continue;
    const source = block.querySelector<HTMLElement>('[data-tw-source]');
    const liveEl = block.querySelector<HTMLElement>('[data-tw-live]');
    if (!source || !liveEl) continue;
    const segments = collectSegments(source);
    const totalLength = segments.reduce((sum, seg) => sum + seg.text.length, 0);
    if (totalLength === 0) continue;
    steps.push({ block, source, liveEl, segments, totalLength, charDelayMs, pauseAfterMs });
  }

  if (steps.length === 0) {
    group.dataset.twState = 'done';
    group.dataset.twDone = 'true';
    onComplete?.();
    return;
  }

  const lastStep = steps[steps.length - 1];
  const cursor = createCursorElement();

  const prefersReduced =
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (prefersReduced || !document.documentElement.classList.contains('motion-ready')) {
    attachPersistentCursor(lastStep.source, cursor, false);
    group.dataset.twState = 'done';
    group.dataset.twDone = 'true';
    onComplete?.();
    return;
  }

  group.dataset.twState = 'running';

  for (const step of steps) {
    step.liveEl.textContent = '';
    step.block.dataset.typing = 'true';
  }

  let stepIndex = 0;
  let charIndex = 0;
  let elapsedMs = 0;
  let pauseRemainingMs = 60;
  let lastTs = 0;
  let finished = false;
  let rafId: number | null = null;
  let mq: MediaQueryList | null = null;
  let onReducedChange: ((event: MediaQueryListEvent) => void) | null = null;

  renderTypedCount(steps[0].liveEl, steps[0].segments, 0, cursor);

  const finalize = (immediate = false): void => {
    if (finished) return;
    finished = true;
    if (rafId !== null) {
      window.cancelAnimationFrame(rafId);
      rafId = null;
    }

    for (const step of steps) {
      step.block.dataset.typing = 'done';
      step.liveEl.textContent = '';
    }

    const reducedNow =
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    attachPersistentCursor(lastStep.source, cursor, !immediate && !reducedNow);

    group.dataset.twState = 'done';
    group.dataset.twDone = 'true';

    window.setTimeout(() => {
      onComplete?.();
    }, immediate ? 0 : 120);
  };

  const tick = (ts: number): void => {
    if (finished) return;
    if (lastTs === 0) {
      lastTs = ts;
      rafId = window.requestAnimationFrame(tick);
      return;
    }

    const dt = Math.min(64, Math.max(0, ts - lastTs));
    lastTs = ts;

    if (pauseRemainingMs > 0) {
      pauseRemainingMs -= dt;
      rafId = window.requestAnimationFrame(tick);
      return;
    }

    const current = steps[stepIndex];
    elapsedMs += dt;
    const charsToAdvance = Math.floor(elapsedMs / current.charDelayMs);

    if (charsToAdvance > 0) {
      elapsedMs -= charsToAdvance * current.charDelayMs;
      charIndex = Math.min(current.totalLength, charIndex + charsToAdvance);
      renderTypedCount(current.liveEl, current.segments, charIndex, cursor);

      if (charIndex >= current.totalLength) {
        if (stepIndex < steps.length - 1) {
          stepIndex += 1;
          charIndex = 0;
          elapsedMs = 0;
          pauseRemainingMs = current.pauseAfterMs;
          current.block.dataset.typing = 'done';
          current.liveEl.textContent = '';
          renderTypedCount(steps[stepIndex].liveEl, steps[stepIndex].segments, 0, cursor);
        } else {
          window.setTimeout(() => finalize(false), current.pauseAfterMs);
          return;
        }
      }
    }

    rafId = window.requestAnimationFrame(tick);
  };

  if (typeof window.matchMedia === 'function') {
    mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    onReducedChange = (event) => {
      if (event.matches) {
        if (!finished) {
          finalize(true);
        } else {
          cursor.dataset.blinking = 'false';
        }
      } else if (finished) {
        cursor.dataset.blinking = 'true';
      }
    };
    mq.addEventListener('change', onReducedChange);
  }

  rafId = window.requestAnimationFrame(tick);
}
