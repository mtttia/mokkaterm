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

The bottom bar always shows what is available: **TAB**, **PANE** and **RESIZE** are keyboard modes you can also click. Read [Keyboard modes](../../guides/keyboard-modes/) next.

## Make it yours

Open **Settings → Theme** to pick one of 13 built-in themes or build your own with the [theme editor](../../guides/themes/). Everything else is in a single TOML file: [Configuration](../../reference/configuration/).
