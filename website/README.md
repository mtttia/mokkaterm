# MokkaTerm website

Astro + Starlight site published at <https://mtttia.github.io/mokkaterm/>.

- **Landing page:** `src/pages/index.astro` (with `src/components/Moka.astro` and `src/styles/landing.css`). Custom, not Starlight.
- **Documentation:** Markdown files in `src/content/docs/docs/`, grouped in `getting-started/`, `guides/`, `reference/` and `project/`. The sidebar is generated from those folders; order a page with `sidebar.order` in its front matter.
- **Screenshots:** the single source is `docs/screenshots/` at the repository root. `npm run sync` (run automatically before `dev` and `build`) copies them into `public/shots/` with English names.
- **Theme of the docs:** `src/styles/docs.css`.

```sh
npm ci
npm run dev      # http://localhost:4321/mokkaterm/
npm run build    # output in dist/
```

## Deploy

`.github/workflows/pages.yml` builds and deploys on every push to `main` that touches `website/`, `docs/screenshots/` or `assets/logo/`. Enable it once under **Settings → Pages → Build and deployment → Source: GitHub Actions**.

`release.yml` ignores changes under `website/`, so editing the site does not publish an app release.

To use a custom domain, set `site` and `base: '/'` in `astro.config.mjs` and update the absolute `/mokkaterm/` links in the Markdown pages (search for `/mokkaterm/`).
