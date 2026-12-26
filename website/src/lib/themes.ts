export interface PreviewTheme {
  id: string;
  label: string;
  imagePath: string;
  alt: string;
}

/**
 * Official ClipX application theme captures shown in the Hero interactive showcase.
 * To add a new theme later, append an entry here with its real capture under public/assets/.
 */
export const PREVIEW_THEMES: readonly PreviewTheme[] = [
  {
    id: 'light',
    label: 'Light',
    imagePath: '/assets/preview.png',
    alt: 'ClipX desktop application in the Light theme showing the Downloads library, sidebar navigation, Smart Download button, Converter, Compressor, and Terminal tools',
  },
  {
    id: 'dark',
    label: 'Dark',
    imagePath: '/assets/preview-dark.png',
    alt: 'ClipX desktop application in the Dark theme showing the Downloads library, sidebar navigation, Smart Download button, Converter, Compressor, and Terminal tools',
  },
];
