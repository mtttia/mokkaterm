---
title: Tabs and panes
description: Create, split, move, resize and close tabs and panes.
sidebar:
  order: 1
---

![Two stacked panes in one tab](/mokkaterm/shots/panes.png)

## Tabs

- Create, close, rename, reorder and select tabs. The bar scrolls horizontally.
- **Drag a tab** along the bar to reorder it: it comes to the front, and takes another tab's place once the pointer passes the middle of it.
- On macOS the tab bar is part of the title bar; in full screen with a single tab it is hidden. On Linux it appears with two or more tabs.
- Tabs are numbered globally (Terminal 1, 2, …). Each tab counts its own panes (Pane 1, 2, 3, … restarting at 1 in every tab).
- A whole tab can be **merged into the tab to its left or right** as panes: its layout sits beside the neighbour's, the sessions stay alive and focus lands on the pane that had it.

## Reopening a closed tab

`Cmd-Shift-T` (`Ctrl-Alt-Shift-T` on Linux) opens the latest closed tab again, in the same place, with its name, its panes and their proportions. Up to ten closed tabs are remembered until you quit.

The shells are **new**: each one starts in the directory the old one was in, but what was running, the scrollback and the history of that session are gone. A tab that closed because its shell ended (`exit`, `Ctrl-D`) is not remembered.

## Panes

- Splits are recursive, side by side or stacked. Each pane keeps its own shell, PTY and terminal state; panes you cannot see keep receiving output.
- Focus, move, resize, close, rename and temporarily maximize panes. When a tab has a single pane its header is hidden.
- **Drag the separator** between two panes to resize them. Only that split moves, and each side keeps at least a tenth of the space and about 80×60 points for every pane in it.
- A pane can be moved into a **new tab**.
- New tabs open at the end of the tab bar, or right after the current one with **Open new tabs next to the current one** (`new_tab_after_current`).
- Pane size is translated into rows and columns and sent to the PTY. When a session ends its pane is removed, and if it was the last one the tab closes too.

## The right-click menu

Right-click a pane for **Copy**, **Paste**, **Clear**, **Find**, the two splits and **Close pane**; it also works with the arrow keys, `Enter` and `Esc`. Programs that use the mouse never receive the right button, so the menu opens over them too.

## Closing safely

By default, closing a tab or pane asks for confirmation only when active processes are found or the state cannot be checked. An idle shell closes immediately.

Two switches in **Settings → General** change that:

- **Confirm before closing a terminal that is running something** (`confirm_close_running`) turns the question off altogether.
- **Always confirm, even when the shell is idle** (`confirm_close_always`) asks for every tab and pane. It is a child of the switch above and does nothing while that one is off.

**Confirm before quitting while something is running** (`confirm_quit_running`) applies the same check to `Cmd-Q` and to closing the window.

That check is a snapshot taken at the moment you close: it may change right after. Builtin commands can look the same as an idle shell, and unrecognised shells are treated as needing confirmation.

## Not remembered across restarts

Tabs, pane names and layout last for the current session. They are not restored on relaunch, and processes do not survive closing the app the way they would with a multiplexer daemon.
