function setupCopyButtons(): void {
  const buttons = document.querySelectorAll<HTMLButtonElement>('[data-copy-text]');
  for (const button of buttons) {
    button.addEventListener('click', async () => {
      const text = button.dataset.copyText;
      if (!text) return;

      const label = button.querySelector<HTMLElement>('span');
      const originalText = label?.textContent ?? 'Copy';

      try {
        await navigator.clipboard.writeText(text);
        button.dataset.copied = 'true';
        if (label) label.textContent = 'Copied';
      } catch {
        button.dataset.copied = 'false';
        if (label) label.textContent = 'Copy failed';
      }

      window.setTimeout(() => {
        delete button.dataset.copied;
        if (label) label.textContent = originalText;
      }, 1800);
    });
  }
}

setupCopyButtons();
