---
title: Themes and appearance
description: Built-in themes, the theme editor, opacity and fonts, all on the Appearance and Terminal pages.
sidebar:
  order: 4
---

![The Appearance page with mode, opacity and the preferred light theme](/mokkaterm/shots/settings-appearance.png)

The theme is global: it changes terminal colours, the tab bar, the status bar, settings and dialogs. The default is **Mokka**, in coffee and cream tones taken from the logo.

## Built-in themes

- **Dark (7):** Mokka, Midnight, Graphite, Deep sea, Aubergine, Dusk, Ghostty.
- **Light (6):** Latte, Cloud, Paper, Mist, Sand, Frost.

Choose **System**, **Light** or **Dark** mode and pick a favourite light and a favourite dark theme. Ghostty also sets its own ANSI palette, which terminal sequences can still change.

## Theme editor

![The theme editor with colour sliders and a live preview](/mokkaterm/shots/theme-editor.png)

The editor creates a theme, duplicates one or edits your own. Give it a name, choose its family (light or dark) and set each of nine colours: terminal background, text and cursor, window background, bars, secondary text, selection, primary colour and borders. Use a hex field or the hue / saturation / lightness sliders and watch the preview update. Built-in themes cannot be edited; duplicate them.

Themes can also be written in the configuration file, see [Configuration](../../reference/configuration/#custom-themes).

## Opacity and font

- Background opacity is adjustable from **50% to 100%**, default **92%**, in the **Display** group of **Settings → Appearance**. How visible the effect is depends on the system and on what sits behind the window.
- Font family and size are in **Settings → Terminal** (see [Settings](../settings/#terminal)); the family applies to open terminals as soon as you press `Enter`. You can also change the size with `Cmd-+` / `Cmd--` or the RESIZE menu. With `font_family = "auto"` MokkaTerm looks for an installed monospace Nerd Font and falls back to a system font.
