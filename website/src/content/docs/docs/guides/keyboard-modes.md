---
title: Keyboard modes
description: The TAB, PANE and RESIZE modes of the bottom bar.
sidebar:
  order: 2
---

The bottom bar shows the actions available. On macOS press `Option-T`, `Option-P` or `Option-N`; on Linux use `Alt-T`, `Alt-P` or `Alt-N`. You can also click modes and actions.

| Mode | Keys |
| --- | --- |
| **TAB** | `n` new tab · `←` / `→` switch tab and stay in the menu · `h` / `l` move the tab left / right and stay in the menu · `j` / `k` merge the tab into the pane layout of the tab on the left / right · `x` close · `r` rename |
| **PANE** | `n` new pane below the active one · arrows to move it · `h` / `j` / `k` / `l` move focus left / down / up / right · `x` close · `c` rename · `t` turn the active pane into a new tab |
| **RESIZE** | Arrows grow the edge in that direction · `h` / `j` / `k` / `l` shrink the left / bottom / top / right edge. With no split on that edge nothing changes. `+` / `-` change the font size (8 to 36 pt, one point at a time), saved to the configuration and shared by all panes |

Directional actions in PANE and RESIZE, plus `+` / `-` in RESIZE, stay active and repeat; so do `←` / `→` and `h` / `l` in TAB. Other recognised actions leave the mode. `Esc` or `Enter` close any mode. When renaming, `Enter` confirms and `Esc` cancels; an empty name keeps the current one.

`Ctrl-T`, `Ctrl-P` and `Ctrl-N` also open the modes when the running program does not claim them.

See the full list in [Shortcuts](../../reference/shortcuts/).
