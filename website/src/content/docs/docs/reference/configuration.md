---
title: Configuration
description: The config.toml file, with every section and key.
sidebar:
  order: 2
---

MokkaTerm reads `mokkaterm/config.toml` from the platform's configuration directory:

- **macOS:** `~/Library/Application Support/mokkaterm/config.toml`
- **Linux:** `$XDG_CONFIG_HOME/mokkaterm/config.toml`, or `~/.config/mokkaterm/config.toml` when `XDG_CONFIG_HOME` is not set.

If the file does not exist the app uses defaults and does not create it. Loading **rejects unknown keys, invalid values and versions other than `1`**, and a configuration error stops startup. Changes made in Settings are validated and saved with an atomic replace.

```toml
version = 1
# default_profile = "work"

[appearance]
language = "en"            # interface language: only en for now
theme = "dark"             # system, dark, light
dark_palette = "mokka"     # mokka, midnight, graphite, deep-sea, aubergine, dusk, ghostty
light_palette = "latte"    # latte, cloud, paper, mist, sand, frost
font_family = "auto"       # monospace Nerd Font if available
font_size = 14.0           # 8.0 to 36.0
background_opacity = 0.92  # 0.50 to 1.00

[terminal]
scrollback = 10000         # 0 to 10000 lines
# option_as_alt = "auto"   # auto, always, never: what Option does (not written when auto)

# Updates; the defaults (true) are not written to the file.
# [updates]
# check = false
# install_on_quit = false   # install a downloaded update when quitting
```

## General behaviour

The **General** page of Settings edits the `[general]` section. It is only written to the file when a flag differs from its default.

```toml
[general]
review_paste = true            # show the paste review window before text reaches the shell
review_paste_multiline_only = false  # review only text with a line break (needs review_paste)
confirm_close_running = true   # ask before closing a terminal that is running a process
confirm_close_always = false   # also ask when the shell is idle (needs confirm_close_running)
confirm_quit_running = true    # ask before quitting while a process is running
restore_session = true         # reopen tabs and panes at launch
copy_on_select = false         # copy the selection as soon as you release the mouse
allow_clipboard_write = true   # let programs write to the clipboard (OSC 52)
bell_attention = true          # bounce the Dock icon on the terminal bell
scroll_on_input = true         # jump to the prompt when typing or pasting
new_tab_after_current = false  # open new tabs next to the current one
agent_notifications = true     # tell me when Claude Code or Codex finish, and for OSC 9/777
notify_tab = true              # highlight the tab that has a notification (needs agent_notifications)
notify_dock = true             # bounce the Dock icon while MokkaTerm is in the background (same)
notify_system = true           # send a system notification while in the background (same)
```

With `review_paste = false`, text is sent without the window, but text that cannot be sent as typed (several lines for a program without bracketed paste, or over 65,536 bytes) is still reviewed. `confirm_close_always` does nothing while `confirm_close_running` is off. When the processes of a tab cannot be inspected, MokkaTerm asks as if something were running.

The **Terminal** page edits `font_family`, `font_size`, `scrollback` and the `[shell]` program, arguments and directory. Shell and scrollback changes apply to terminals opened afterwards; profiles and environment variables stay in the file. See [Settings](../../guides/settings/) for every page.

## When the file cannot be read

If `config.toml` exists but is invalid (broken TOML, an unknown key, a value out of range, a version other than `1`, an invalid theme or shortcut) MokkaTerm still opens, without a shell, and shows a window with the path and the reason. **Reset to factory settings** moves the file next to the original as `config.toml.broken` (`.broken-2`, `.broken-3` if that exists: nothing is deleted or overwritten), starts with the defaults and opens the first tab. **Quit** closes the app. Dismissing the window any other way also quits.

## Shell and profiles

```toml
[shell]
# program = "/bin/zsh"     # omitted: the default shell as a login shell
# args = ["-i"]            # requires an explicit program
# directory = "/existing/path"

[shell.env]
# EDITOR = "vim"

[profiles.work]
# program = "/bin/zsh"
# args = ["-i"]
# directory = "/existing/path"
```

Named profiles live in `[profiles.name]` and are selected with `default_profile`; without one the `[shell]` section is used. If you set `program`, add the options you want to `args`, including those for a login shell. `TERM` and `COLORTERM` are managed by MokkaTerm and cannot be overridden in `[shell.env]`.

The shell gets `TERM=xterm-256color`, `COLORTERM=truecolor` and `TERM_PROGRAM=MokkaTerm`. If your shell has no `cls`, add `alias cls=clear` to its own configuration; MokkaTerm never adds aliases.

## Custom themes

The id is lowercase, with digits and `-`, and cannot equal a built-in theme. Use it as `dark_palette` or `light_palette` according to `mode`.

```toml
[themes.my-theme]
name = "My theme"
mode = "dark"             # dark, light
background = "#1f130d"    # terminal background
foreground = "#f0e2cf"    # terminal text
cursor = "#e39b45"
window = "#241810"        # settings and dialogs background
bar = "#33241b"           # tab and status bars, cards
muted = "#9a8a7a"         # secondary text
selected = "#5b3d20"      # selected item
accent = "#e39b45"        # primary colour
border = "#4a3a2e"
```

Colours must be `#rrggbb`.

## Shortcuts

```toml
[shortcuts]
"tab.new" = "cmd+shift+n"
"font.increase" = "cmd+="
```

Modifiers are `cmd`, `ctrl`, `alt` and `shift`; the key goes last, separated by `+`. Omitted actions keep their default. All ids are listed in [Shortcuts](../shortcuts/#action-ids-for-the-config-file).
