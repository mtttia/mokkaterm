---
title: Command palette
description: Run any command, or flip a setting, from one searchable list.
sidebar:
  order: 6
---

Press `Cmd-Shift-P` (`Ctrl-Shift-P` on Linux), or choose **Commands** in the bottom bar. The palette lists every command for tabs, panes and resizing, the search, prompt and mode actions, and the settings you switch often.

## What is in it

| Group | Examples |
| --- | --- |
| Tab | New tab, close, rename, reset the name, next and previous, merge into the pane layout |
| Pane | Split, close, maximize, move to a new tab, rename, focus and move in any direction |
| Resize | Grow or shrink the pane in each direction |
| Search | Find in the output |
| Shell | Jump between prompts, select the output of the last command |
| Mode | Enter TAB, PANE or RESIZE mode |
| View | Font size, the palette itself, settings |
| Settings | Every switch of the General page, update checks, how new tabs are named, the Option key |
| Appearance | Follow the system, use the light theme, use the dark theme |
| App | Open any Settings page, quit |

Switches show **On** or **Off** on the right and flip when you run them, so a setting is one search away: type `paste` and press `Enter`. Choices such as the theme or the Option key show **Current** on the one in use. Commands that have a shortcut show it in the same place, which is the quickest way to learn them.

## Using it

- Type to filter. Every word must appear in the title or its group, in any order (`close pane` and `pane close` find the same command), or type the initials (`nt` finds *New tab*).
- `↑` and `↓`, or `Ctrl-P` and `Ctrl-N`, move the selection; `PageUp` and `PageDown` jump by eight.
- `Enter` runs the selected command, `Esc` or a click outside closes the palette. Nothing you type reaches the shell while it is open.

The shortcut is an ordinary action, `palette.open`, and can be changed in **Settings → Shortcuts**.
