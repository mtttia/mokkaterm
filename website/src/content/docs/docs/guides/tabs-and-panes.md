---
title: Tabs and panes
description: Create, split, move, resize and close tabs and panes.
sidebar:
  order: 1
---

![Two stacked panes in one tab](/mokkaterm/shots/panes.png)

## Tabs

- Create, close, rename, reorder and select tabs. The bar scrolls horizontally.
- On macOS the tab bar is part of the title bar; in full screen with a single tab it is hidden. On Linux it appears with two or more tabs.
- Tabs are numbered globally (Terminal 1, 2, …). Each tab counts its own panes (Pane 1, 2, 3, … restarting at 1 in every tab).
- A whole tab can be **merged into the tab to its left or right** as panes: its layout sits beside the neighbour's, the sessions stay alive and focus lands on the pane that had it.

## Panes

- Splits are recursive, side by side or stacked. Each pane keeps its own shell, PTY and terminal state; panes you cannot see keep receiving output.
- Focus, move, resize, close, rename and temporarily maximize panes. When a tab has a single pane its header is hidden.
- A pane can be moved into a **new tab**.
- Pane size is translated into rows and columns and sent to the PTY. When a session ends its pane is removed, and if it was the last one the tab closes too.

## Closing safely

Closing a tab or pane asks for confirmation only when active processes are found or the state cannot be checked. An idle shell closes immediately.

That check is a snapshot taken at the moment you close: it may change right after. Builtin commands can look the same as an idle shell, and unrecognised shells are treated as needing confirmation.

## Not remembered across restarts

Tabs, pane names and layout last for the current session. They are not restored on relaunch, and processes do not survive closing the app the way they would with a multiplexer daemon.
