---
title: Terminal emulation
description: What the terminal engine supports.
sidebar:
  order: 3
---

MokkaTerm draws the grid interpreted by the engine of Alacritty (`alacritty_terminal`).

- Cell grid, ANSI/VT sequences, 16 and 256 colours and **true colour**, cursor, wrapping and the alternate screen.
- Scrollback is configurable up to **10,000 lines**.
- UTF-8 text, combining characters and wide characters. A monospace Nerd Font is picked automatically when installed.
- Replies to cursor-position, colour and text-area-size queries; application cursor mode, focus reporting and bracketed paste when requested by the program.
- Mouse reporting, with `Shift` to bypass it. See [Selection, copy and paste](../../guides/copy-and-paste/).
- OSC 52 clipboard **write**, never read.
- On macOS the **BEL** character bounces the Dock icon when the app is inactive. Try it with `printf '\a'`. A program must actually send BEL: an external notification, such as one configured in Codex, is not intercepted.

## Shells and processes

Commands are run by your shell or the system, not reimplemented: `ls`, `cd`, `git` and `ssh` work when available. Pane sessions run on a real PTY with job control, signals, resize and child processes. MokkaTerm is meant to work with Oh My Zsh, Oh My Posh, Starship, Powerlevel10k and Nerd Fonts when you have them installed.

The direct child process is terminated and reaped when needed; complete handling of descendants and process groups is still incomplete.
