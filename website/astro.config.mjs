// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

// Served from https://mtttia.github.io/mokkaterm/. With a custom domain,
// set `site` to it and `base` to '/'.
export default defineConfig({
  site: 'https://mtttia.github.io',
  base: '/mokkaterm',
  trailingSlash: 'always',
  integrations: [
    starlight({
      title: 'MokkaTerm',
      description:
        'MokkaTerm is a keyboard-first terminal emulator for macOS, written in Rust: tabs, split panes, themes, no telemetry.',
      logo: { light: './src/assets/mark.svg', dark: './src/assets/mark-dark.svg', alt: 'MokkaTerm' },
      favicon: '/favicon.svg',
      social: [
        { icon: 'github', label: 'GitHub', href: 'https://github.com/mtttia/mokkaterm' },
      ],
      editLink: {
        baseUrl: 'https://github.com/mtttia/mokkaterm/edit/main/website/',
      },
      customCss: ['./src/styles/docs.css'],
      lastUpdated: true,
      sidebar: [
        { label: 'Getting started', items: [{ autogenerate: { directory: 'docs/getting-started' } }] },
        { label: 'Using MokkaTerm', items: [{ autogenerate: { directory: 'docs/guides' } }] },
        { label: 'Reference', items: [{ autogenerate: { directory: 'docs/reference' } }] },
        { label: 'Project', items: [{ autogenerate: { directory: 'docs/project' } }] },
      ],
    }),
  ],
});
