---
title: Architecture
description: The stack, the flow of a session and the repository layout.
sidebar:
  order: 1
---

## Stack

| Area | Implementation |
| --- | --- |
| Language and build | Rust, edition 2024; Cargo workspace. |
| Interface | GPUI 0.2.2; `gpui-component` 0.5.1 for the multi-line field in the paste dialog. |
| Emulation | `alacritty_terminal` 0.26 for the VT parser, grid, modes and terminal state. |
| Processes and I/O | `portable-pty` 0.9 for PTY and shells; `sysinfo` to check processes before closing. |
| Concurrency | Dedicated threads, bounded `std::sync::mpsc` channels and `async-channel` to pass events to the GUI. |
| Configuration | `serde` and `toml`; `dirs` for paths and `tempfile` for atomic saves. |
| macOS integration | `objc2` and AppKit for the Dock attention request and window dragging. |

## Flow of a session

```text
keyboard / mouse ──► GUI (GPUI): tabs and panes
                          │  input and resize
                          ▼
                    PTY session (portable-pty) ◄──► shell and processes
                          │  output in blocks
                          ▼
                    threads + bounded channels
                          ▼
                    parser and grid (alacritty_terminal)
                          │  cells and events ──► GUI
                          └─ terminal replies ──► PTY
config.toml feeds both the GUI and the PTY
```

The PTY reader does blocking reads on a dedicated thread; a controller handles writes, resizing and the lifecycle of the child process. Bounded queues apply backpressure to output. A bridge carries events to the GUI, which processes blocks in groups and updates rendering. Replies produced by the terminal engine are written back to the PTY.

Each pane pairs a GPUI view with a session and its terminal engine. The layout is a recursive tree of panes and splits; the workspace crate computes positions, proportions and minimum sizes. The active view receives input while the other sessions keep processing output.

## Repository layout

```text
.github/workflows/          Release pipeline (macOS, Apple Silicon) and site deploy
scripts/                    macOS packaging (.app, .dmg, .zip) and update manifest
Cargo.toml                  Cargo workspace
crates/
  app/                      GPUI window, rendering, input, tabs and panes
  terminal/                 VT engine adapter, grid and selection
  pty/                      PTY, I/O threads and process activity checks
  config/                   TOML preferences, validation and saving
  workspace/                Workspace and layout model and operations
  i18n/                     Interface strings (English) and the t / tr functions
  update/                   Updates: signed manifest, versions, public key, download and install
docs/                       Project specification and screenshots
website/                    This site (Astro + Starlight)
```

The workspace model is separate from the GUI and includes validation and serialization. The app works on the in-memory layout and saves it with this model, in a single workspace, so that the next launch can rebuild it with new shells.

## Interface strings

Visible text is not in the code: it lives in `crates/i18n/locales/en.txt`, one `key = text` line per entry (`#` for comments, `{name}` for placeholders). Code requests them with `t("settings.title")` or, with placeholders, `tr("tab.default_name", &[("number", "2")])`. The language is set with `appearance.language`; for now `en` is the only valid value.

To add a language, create `crates/i18n/locales/<code>.txt` with the same keys and placeholders as `en.txt`, register it in `Locale` and `SUPPORTED` in `crates/i18n/src/lib.rs`, and run `cargo test -p mokkaterm-i18n`.
