---
title: Selection, copy and paste
description: Mouse selection, the paste confirmation dialog and clipboard writes from programs.
sidebar:
  order: 5
---

## Selecting text

- Click and drag selects characters. **Double-click** selects a word (drag to extend word by word); **triple-click** selects a line, copied without the trailing newline so pasting it does not run the command.
- `Shift`-click extends the selection. Dragging near the edge or using the wheel scrolls the history.
- Copy with `Cmd-C` (`Ctrl-Shift-C` on Linux).
- When a program enables mouse reporting the wheel goes to the program; hold `Shift` to select text or scroll the terminal history instead. In the alternate screen with alternate scroll on, the wheel sends the up and down arrows.

## Dropping files

Drag files or folders onto a pane to type their paths, escaped for the shell and separated by spaces. Nothing runs until you press `Enter`, so a drop is not reviewed like a paste. A name with control characters (a newline, for instance) is refused.

## Paste confirmation

![The paste confirmation dialog](/mokkaterm/shots/paste-dialog.png)

By default every paste opens a dialog with an editable multi-line field. You can turn the dialog off in **Settings → General → Review text before pasting** (`review_paste = false`); see below for what is still reviewed. To keep the dialog only for text with several lines, turn on **Only review text with several lines** (`review_paste_multiline_only = true`): a single line is pasted straight away, while a line that ends with a line break is still reviewed because it would run as soon as it is pasted. **Cancel** closes it; **Paste** sends the edited text to the original pane. `Esc` cancels and `Cmd-Enter` (`Ctrl-Enter` on Linux) confirms.

Before sending:

- non-text control characters are removed;
- text over **65,536 bytes** is rejected;
- multi-line text is rejected if the program in the pane has not enabled bracketed paste. The dialog tells you why.

Bracketed paste adds the delimiters the protocol requires.

### With the review turned off

Text that is safe to send as typed goes straight to the shell, after the same control-character filter. Text that cannot be sent as typed is **still reviewed**: multi-line text for a program without bracketed paste, and anything over 65,536 bytes. The off switch lowers the friction, not the protection.

## Copy on select

Turn on **Copy text when you select it** (`copy_on_select`) to copy the selection to the clipboard as soon as you release the mouse. It is off by default.

## Clipboard writes from programs (OSC 52)

OSC 52 is enabled for **writing only**, and **Let programs write to the clipboard** (`allow_clipboard_write`) turns it off entirely. A program (Claude Code copies its selection this way) can write to the system clipboard, only from the active pane, up to 1 MiB, and it cannot read the clipboard. Pasting still goes through the review described above. OSC sequences over 4,096 bytes (512 KiB for OSC 52) are discarded up to the terminator to bound parser memory.
