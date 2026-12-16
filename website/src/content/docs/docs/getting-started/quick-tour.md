---
title: Quick tour
description: Your first five minutes with MokkaTerm.
sidebar:
  order: 2
---

![MokkaTerm with one tab open](/mokkaterm/shots/terminal.png)

On launch MokkaTerm opens your **login shell** in one tab. It respects your `PATH`, environment and dotfiles, and never edits `.zshrc`, `.bashrc` or any other file.

## Try these

| Do this | Result |
| --- | --- |
| `Cmd-T` | New tab |
| `Cmd-D` | Split the pane side by side |
| `Cmd-Shift-D` | Split the pane top and bottom |
| `Option-P` | Open **PANE** mode in the bottom bar |
| `Cmd-,` | Open settings |
| `Cmd-+` / `Cmd--` | Change the font size |

The bottom bar always shows what is available: **TAB**, **PANE** and **RESIZE** are keyboard modes you can also click. Press `Cmd-Shift-P` for the [command palette](../../guides/command-palette/), which finds every command and setting. Read [Keyboard modes](../../guides/keyboard-modes/) next.

## Make it yours

[Settings](../../guides/settings/) has five pages: **General** (confirmations, pasting, clipboard, bell, notifications), **Appearance** (13 built-in themes and the [theme editor](../../guides/themes/)), **Terminal** (font, scrollback, Option key, shell), **Shortcuts** and **About**. Everything in it is also in a single TOML file: [Configuration](../../reference/configuration/).
