---
title: Shortcuts
description: Default keyboard shortcuts on macOS and Linux, and how to change them.
sidebar:
  order: 1
---

![The Shortcuts screen with search](/mokkaterm/shots/shortcuts.png)

Defaults below. Every shortcut except the fixed ones can be changed in **Settings → Shortcuts**: click a combination and press the new keys (`Esc` cancels). A new combination must include `Cmd`, `Ctrl` or `Alt` and cannot already be used. **Reset** restores one shortcut, **Reset all** restores every one. The fixed shortcuts (copy, paste, history, word movement and leaving menus) are listed but cannot be edited.

| Action | macOS | Linux |
| --- | --- | --- |
| New tab | `Cmd-T` | `Ctrl-Shift-T` |
| Close tab | `Cmd-W` | `Ctrl-Shift-W` |
| Reopen closed tab | `Cmd-Shift-T` | `Ctrl-Alt-Shift-T` |
| Rename tab | `Cmd-Shift-R` | `Ctrl-Shift-R` |
| Reorder tab | `Cmd-Option-Shift-PageUp` / `PageDown` | `Ctrl-Alt-Shift-PageUp` / `PageDown` |
| Merge tab into the pane layout of the tab on the left / right | `Cmd-Option-Shift-J` / `K` | `Ctrl-Alt-Shift-J` / `K` |
| Next / previous tab | `Ctrl-Tab` / `Ctrl-Shift-Tab`; `Cmd-Shift-]` / `Cmd-Shift-[` | `Ctrl-Tab` / `Ctrl-Shift-Tab` |
| Split side by side | `Cmd-D` | `Ctrl-Shift-D` |
| Split top and bottom | `Cmd-Shift-D` | `Ctrl-Alt-Shift-D` |
| Close pane | `Cmd-Shift-W` | `Ctrl-Alt-Shift-W` |
| Maximize / restore pane | `Cmd-Shift-Enter` | `Ctrl-Shift-Enter` |
| Move pane to a new tab | `Cmd-Shift-E` | `Ctrl-Shift-E` |
| Switch pane | `Cmd-Option-←` / `→` | `Ctrl-Alt-←` / `→` |
| Move pane | `Cmd-Option-Shift-←` / `→` | `Ctrl-Alt-Shift-←` / `→` |
| Resize pane | `Cmd-Option-↑` / `↓` | `Ctrl-Alt-↑` / `↓` |
| Increase / decrease font | `Cmd-+` / `Cmd--` | `Ctrl-Shift-+` / `Ctrl-Shift--` |
| Clear screen and scrollback | `Cmd-K` | `Ctrl-Shift-K` |
| Command palette | `Cmd-Shift-P` | `Ctrl-Shift-P` |
| Settings | `Cmd-,` | `Ctrl-Shift-,` |
| Scroll history | `Shift-PageUp` / `Shift-PageDown` | `Shift-PageUp` / `Shift-PageDown` |
| Move cursor by word | `Option-←` / `→` | `Alt-←` / `→` |
| Copy / paste | `Cmd-C` / `Cmd-V` | `Ctrl-Shift-C` / `Ctrl-Shift-V` |
| TAB / PANE / RESIZE mode | `Option-T` / `P` / `N` | `Alt-T` / `P` / `N` |

In settings, `Esc` closes the theme editor or returns to the terminal.

## Action ids for the config file

Used under `[shortcuts]`: `tab.new`, `tab.close`, `tab.reopen`, `tab.rename`, `tab.next`, `tab.previous`, `tab.move_left`, `tab.move_right`, `tab.to_pane_left`, `tab.to_pane_right`, `pane.split_horizontal`, `pane.split_vertical`, `pane.close`, `pane.maximize`, `pane.to_new_tab`, `pane.next`, `pane.previous`, `pane.move_next`, `pane.move_previous`, `palette.open`, `pane.grow`, `pane.shrink`, `mode.tab`, `mode.pane`, `mode.resize`, `font.increase`, `font.decrease`, `settings`, `terminal.clear`.

A value replaces all default combinations of that action. `tab.reopen` and `terminal.clear` were added later: if your file already gives their keys to another action, your choice wins and they stay without a shortcut. See [Configuration](../configuration/).
