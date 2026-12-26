# ClipX Official Website

Static website for [ClipX](https://github.com/vegecederi/ClipX), prepared for GitHub Pages deployment at `https://vegecederi.github.io/ClipX/`.

Completely independent from the Rust Cargo workspace.

## Stack

- **Astro** (static output)
- **TypeScript** (strict mode)
- **Native CSS** with CSS Custom Properties (Light, Dark, System themes)
- **Semantic HTML**
- **GitHub REST API** (unauthenticated public endpoints with caching and fallback)

No React, Tailwind CSS, runtime UI frameworks, or external CDN requests.

## Structure

```text
website/
├── public/
│   ├── assets/           # Official ClipX artwork (preview.png, preview-dark.png, clipx.svg, simple.svg)
│   ├── fonts/            # Self-hosted JetBrains Mono TTF weights + OFL license
│   └── favicon.svg       # Exact copy of assets/icons/app/clipx.svg
├── src/
│   ├── components/       # Navbar, Hero, PreviewShowcase, FeaturesStrip, Footer, Icons
│   ├── layouts/          # BaseLayout (SEO, @font-face, anti-FOUC theme/preview/motion bootstrap)
│   ├── lib/              # Site config/base-path helper, preview theme registry, GitHub API client, and WebGPU liquid-glass engine
│   ├── pages/            # Currently: index.astro, download.astro
│   ├── scripts/          # Scroll dock + nav/theme/dropdown, 3D preview & showcase, entrance typewriter, release hydration, copy helper
│   └── styles/           # tokens.css, global.css, components.css, liquid-glass.css
├── astro.config.mjs      # site: https://vegecederi.github.io, base: /ClipX
├── package.json
├── package-lock.json
└── tsconfig.json
```

## Development

Requires Node.js `>= 22.12.0`.

```bash
cd website
npm install
npm run dev
```

With `base: '/ClipX'` configured, the local dev server serves the site at:

```text
http://localhost:4321/ClipX/
```

## Verification & Build

```bash
cd website
npm run check     # Astro + TypeScript checks
npm run build     # Static production build into dist/
npm run preview   # Preview built site locally at /ClipX/
```

## Shared Official Assets

The files under `public/assets/`, `public/fonts/`, and `public/favicon.svg` are unmodified copies of:

- `docs/media/preview.png`
- `assets/icons/app/clipx.svg`
- `assets/icons/app/simple.svg`
- `assets/fonts/jetbrains-mono/*`

The `.github/workflows/website.yml` workflow verifies byte-for-byte parity using `cmp -s` before building.

## GitHub Release Integration

`src/lib/github.ts` reads the public repository and latest-release endpoints for `vegecederi/ClipX`:

- Detects the visitor OS (`windows`, `linux`, `macos`, `other`) to recommend the matching download.
- Identifies Windows installers (`.exe`) and Linux AppImages (`.AppImage`), plus `SHA256SUMS.txt` and CycloneDX `.cdx.json` SBOMs dynamically from release assets.
- Validates that every download URL stays under `https://github.com/vegecederi/ClipX/`.
- Caches responses in `localStorage` for 15 minutes to avoid rate-limit pressure.
- Falls back cleanly to `https://github.com/vegecederi/ClipX/releases/latest` when offline or rate-limited.
- Uses zero tokens or secrets.

## Future Pages

To avoid 404s or invented documentation during this initial phase:

- **Home** (`/ClipX/`), **Download** (`/ClipX/download/`), and **About** (`/ClipX/about/`) are dedicated static pages.
- **Features** anchors to the `#features` section on Home.
- Links to Documentation (`README.md#getting-started`), Releases/Changelog (`/releases`), Issues/Roadmap (`/issues`), Security, and Third-party notices remain accessible from the **About** page and footer.

When ready, add `features.astro`, `docs.astro`, `changelog.astro`, or `roadmap.astro` under `src/pages/` and update `getNavItems()` in `src/lib/site.ts`.

## GitHub Pages Deployment

`.github/workflows/website.yml` builds and checks `website/` on pull requests and deploys to GitHub Pages on pushes to `main` (or manual `workflow_dispatch`) when GitHub Pages is configured to use **GitHub Actions** as its source. Existing Rust CI and release workflows are untouched.

## Liquid Glass Rendering Engine

Located in `wasm/liquid-glass/`, `scripts/build-wasm.sh`, `src/lib/liquid-glass/`, and `src/styles/liquid-glass.css` (MIT-authorized adaptation of the `vidro-liquido` optical engine, completely independent from the main ClipX Cargo workspace):

- **Rust + WebAssembly Optical Core (`wasm/liquid-glass/`):** zero-dependency standalone crate (`[workspace]` isolated) computing the convex Squircle profile, Cauchy dispersion (`n_d`, `nF - nC`), Snell's law ray tracing through curved top + flat base + air gap, exact unpolarized Fresnel with total internal reflection, a quadratic `256×2 rgba32float` lookup table, and 240 Hz damped springs exposed via linear memory (`uniforms_ptr()`, `lut_ptr()`, no `wasm-bindgen`).
- **Dual GPU Backends (`backends/webgpu.ts` + `backends/webgl.ts`):** identical multi-pass pipeline (`scene` → separable 33-tap `soft` blur → separable 33-tap `heavy` blur → 7-wavelength `glass` shader) sharing the exact same WASM core and LUT. Automatic fallback order: **WebGPU + WGSL → WebGL 2 + GLSL → CSS fallback** (`?backend=webgl` and `?backend=css` supported for local testing; diagnostics available via `window.__clipxGlass()`).
- **Backdrop Sampling (`backdrop.ts`):** mirrors known live DOM layers (background, cards, dividers, real `preview.png`/`preview-dark.png`, and `JetBrains Mono` text line boxes) into a high-resolution offscreen `Canvas2D` plus a 64-px luminance map for hysteresis contrast adaptation. Updated strictly on dirty events (load, resize, theme/preview switch, release hydration) — never re-rasterized per scroll frame.
- **Rebuilding WASM:** requires `rustup target add wasm32-unknown-unknown`.

```bash
cd website
npm run build:wasm
cargo test --manifest-path wasm/liquid-glass/Cargo.toml --locked
```

Output lands at `website/public/wasm/liquid_glass.wasm` and is served from `/ClipX/wasm/liquid_glass.wasm` on GitHub Pages.

