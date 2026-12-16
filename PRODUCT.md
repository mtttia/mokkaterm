# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Stack

Astro with Starlight, in `website/`. Documentation is Markdown/MDX; the landing page is a custom Astro page. Deployed to GitHub Pages at `https://mtttia.github.io/mokkaterm` by a GitHub Actions workflow on every change to `website/` or the documentation. The site is English-only, matching the app's interface.

## Users

Developers on macOS (Apple Silicon) who live in the terminal all day and manage several shells at once: tabs and split panes for servers, editors, git and ssh sessions. They are keyboard-first, already know Ghostty, WezTerm, Zellij or Warp, and judge a terminal in seconds from what it shows and how it feels.

## Product Purpose

MokkaTerm is an experimental desktop terminal emulator written in Rust. Every pane runs an independent shell on a real PTY; the window draws the grid interpreted by Alacritty's terminal engine (`alacritty_terminal`) with GPUI. The website introduces it, gets the visitor to download it from GitHub Releases, and hosts the documentation (install, configuration, shortcuts, themes, architecture). Success: a visitor understands what it is, downloads the `.dmg`, and later finds answers in the docs.

## Positioning

A minimal, keyboard-first terminal whose tabs and panes are driven by bottom-bar modes (TAB / PANE / RESIZE) that are also clickable, with a coffee-and-cream identity (the Mokka theme, the moka-pot logo), a built-in theme editor, a paste-confirmation dialog, and no cloud dependency, accounts or telemetry. The only network call is a signed, daily check for a newer release.

## Operating Context

Daily use in a terminal on macOS 13+ on Apple Silicon. Releases are published automatically to GitHub Releases on every push to `main`; the app is unsigned and not notarized, so the first launch needs `xattr -d com.apple.quarantine`. Config lives in `~/Library/Application Support/mokkaterm/config.toml`.

## Capabilities and Constraints

- Tabs and recursive split panes; each pane has its own PTY and shell; panes can move to a new tab, and a tab can be merged into a neighbour as panes.
- Alacritty-based emulation: ANSI/VT, 256 colours and true colour, scrollback up to 10,000 lines, UTF-8, Nerd Font auto-detection, mouse reporting, OSC 52 write-only clipboard, bracketed paste.
- 13 built-in themes (7 dark, 6 light) plus a theme editor; adjustable background opacity (50–100%); configurable shortcuts.
- Paste confirmation dialog: control characters stripped, 64 KiB limit.
- Signed update checks (minisign); no telemetry.
- Real platform support today: macOS on Apple Silicon only (Linux builds from source, untested; Windows not in scope). Not signed or notarized. Closing a tab or pane ends the whole session's processes (SIGHUP, then SIGKILL after 0.6 s), not only the shell. Tabs and layout are not restored after restart.
- Roadmap (not shipped, must be labelled as such): plugins, then Linux and Windows polish.
- The license is not stated in the repository: do not claim one.

## Brand Commitments

Name: MokkaTerm. Logo: a stylised moka pot with rising coffee aroma and a `>_` prompt on the boiler (`assets/logo/`). Logo colours: espresso `#2B1A12`, facet `#4A2F22`, cream `#E39B45`. The default theme, Mokka, uses coffee and cream tones from the logo. Voice: plain, precise, honest about the prototype state.

## Evidence on Hand

Real screenshots in `docs/screenshots/` (terminal, panes, themes, theme editor, shortcuts, paste dialog). Real logo files in `assets/logo/`. The full feature list, shortcut tables and config reference are in `README.md` and `docs/project.md`. No testimonials, user counts, benchmarks, download numbers or press exist; none may be invented.

## Product Principles

1. Keyboard-first, UI minimal; the mouse works but never is required.
2. Honest about maturity: experimental, macOS ARM only, unsigned.
3. No cloud, no accounts, no telemetry; the user's shell and dotfiles are never modified.
4. The terminal owns the screen: chrome stays quiet, the identity lives in colour and detail.

## Accessibility & Inclusion

Landing and docs target WCAG AA contrast and keyboard navigation, honour `prefers-reduced-motion`, and keep all content readable without JavaScript.
