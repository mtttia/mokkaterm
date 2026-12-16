---
title: Settings
description: The five pages of Settings, and the behaviour flags of the General page.
sidebar:
  order: 3
---

Open Settings with `Cmd-,` or the gear at the bottom right. A sidebar lists five pages; `Esc` or **Back to terminal** returns to the terminal. Every change is validated, applied at once and saved to [`config.toml`](../../reference/configuration/) with an atomic replace. Nothing needs a restart.

Each setting is a row: its name and a line of help on the left, its control on the right. Related rows share a card.

## General

![The General page: closing confirmations and pasting](/mokkaterm/shots/settings-general.png)

What MokkaTerm asks, pastes and reacts to. Every flag is a switch and the whole row is the click target.

**Closing**

| Setting | Default | Effect |
| --- | --- | --- |
| Confirm before closing a terminal that is running something | on | Closing a tab or pane asks when a process is running, or when the state cannot be checked. |
| Always confirm, even when the shell is idle | off | Asks for every tab and pane you close. It depends on the setting above and is dimmed while that one is off. |
| Confirm before quitting while something is running | on | Applies to `Cmd-Q` and to closing the window, which used to quit without asking. |

![The dependent switch is dimmed while its parent is off](/mokkaterm/shots/settings-general-dependent.png)

**Pasting and clipboard**

| Setting | Default | Effect |
| --- | --- | --- |
| Review text before pasting | on | Shows the [paste window](../copy-and-paste/#paste-confirmation) before text reaches the shell. |
| Only review text with several lines | off | A single line is pasted straight away; text with a line break, even a trailing one, is still reviewed. Needs the option above. |
| Copy text when you select it | off | The selection goes to the clipboard when you release the mouse. |
| Let programs write to the clipboard | on | Allows OSC 52 writes from programs such as Claude Code or tmux. Programs can never read the clipboard. |

**Behaviour**

| Setting | Default | Effect |
| --- | --- | --- |
| Reopen tabs and panes at launch | on | [Brings back](../tabs-and-panes/#tabs-and-panes-at-the-next-launch) the last tabs with new shells in the same folders. Turning it off deletes the saved state. |
| Scroll to the prompt when you type | on | Typing or pasting while you read history brings the view back to the bottom. |
| Ask for attention on the bell | on | Bounces the Dock icon when a program rings the terminal bell. |
| Open new tabs next to the current one | off | Otherwise a new tab goes to the end of the tab bar. |

**Notifications**

| Setting | Default | Effect |
| --- | --- | --- |
| Notify when Claude Code or Codex finishes | on | Master switch for the three options below. Claude Code and Codex are recognised by the process running in the pane; programs can also ask with `OSC 9` or `OSC 777`. |
| Highlight the tab | on | A tab with a notification, while you are on another tab, gets a tinted background, a bold label and an underline until you open it. Nothing shows for the pane you are looking at. |
| Make the Dock icon jump | on | While MokkaTerm is in the background, the icon bounces until you bring the window forward (macOS). |
| Send a system notification | on | While MokkaTerm is in the background, a notification names the agent and the tab. It never contains terminal output. |

The three options depend on the master switch and are dimmed while it is off.

**Updates:** *Check for updates automatically*, on by default, and *Install downloaded updates when you quit*, on by default. See [Updates and privacy](../../reference/updates/).

## Appearance

![The Appearance page with mode, opacity and the preferred light theme](/mokkaterm/shots/settings-appearance.png)

System, light or dark mode, background opacity, the preferred light and dark themes and your own themes. See [Themes and appearance](../themes/).

## Terminal

![The Terminal page with font, scrollback and shell](/mokkaterm/shots/settings-terminal.png)

- **Font family**: type a font name and press `Enter`. The font changes in every open terminal, and the page shows which font is in use. `auto` picks an installed Nerd Font.
- **Font size**: 8 to 36 pt, with the same steps as the zoom shortcuts.
- **Scrollback**: 0 to 10,000 lines in steps of 1,000, for terminals opened from now on.
- **Option key** (macOS): *Auto* types the ASCII character your layout gives to `Option` (`@` is `Option-ò` on an Italian keyboard) and keeps `Option` as Meta for the rest, so `Option-b` and `Option-f` still move by word. *Meta* makes every `Option` combination Meta. *Characters* always types what the layout produces.
- **Shell**: program, arguments (separated by spaces) and starting directory for new terminals. Press `Enter` in a field to apply it. A program with a path must exist and the directory must be a folder, otherwise the field reports the problem and nothing is saved. A leading `~` is expanded.

Profiles and environment variables are not edited here; set them in the [configuration file](../../reference/configuration/#shell-and-profiles). When `default_profile` is set, the Shell fields are not used and the page says so.

## Shortcuts

![The Shortcuts page](/mokkaterm/shots/shortcuts.png)

Search, click a shortcut and press the new keys. Conflicts are refused with the name of the action that already uses the keys. See [Shortcuts](../../reference/shortcuts/).

## About

![The About page with the version, update check and configuration file](/mokkaterm/shots/settings-about.png)

The running version with **Check now**, the path of the configuration file with **Show in Finder**, and the state of the update: available, downloading, ready (with **Install now**) or failed (with **Retry download**).
