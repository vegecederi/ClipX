import { defineConfig } from 'astro/config';

export default defineConfig({
  site: 'https://vegecederi.github.io',
  base: '/ClipX',
  output: 'static',
  trailingSlash: 'always',
  compressHTML: true,
  devToolbar: {
    enabled: false,
  },
  build: {
    assets: '_astro',
  },
});
