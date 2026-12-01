---
title: Selection, copy and paste
description: Mouse selection, the paste confirmation dialog and clipboard writes from programs.
sidebar:
  order: 4
---

## Selecting text

- Click and drag selects characters. **Double-click** selects a word (drag to extend word by word); **triple-click** selects a line, copied without the trailing newline so pasting it does not run the command.
- `Shift`-click extends the selection. Dragging near the edge or using the wheel scrolls the history.
- Copy with `Cmd-C` (`Ctrl-Shift-C` on Linux).
- When a program enables mouse reporting the wheel goes to the program; hold `Shift` to select text or scroll the terminal history instead. In the alternate screen with alternate scroll on, the wheel sends the up and down arrows.

## Paste confirmation

![The paste confirmation dialog](/mokkaterm/shots/paste-dialog.png)

Every paste opens a dialog with an editable multi-line field. **Cancel** closes it; **Paste** sends the edited text to the original pane. `Esc` cancels and `Cmd-Enter` (`Ctrl-Enter` on Linux) confirms.

Before sending:

- non-text control characters are removed;
- text over **65,536 bytes** is rejected;
- multi-line text is rejected if the program in the pane has not enabled bracketed paste. The dialog tells you why.

Bracketed paste adds the delimiters the protocol requires.

## Clipboard writes from programs (OSC 52)

OSC 52 is enabled for **writing only**. A program (Claude Code copies its selection this way) can write to the system clipboard, only from the active pane, up to 1 MiB, and it cannot read the clipboard. Pasting still goes through the confirmation dialog. OSC sequences over 4,096 bytes (512 KiB for OSC 52) are discarded up to the terminator to bound parser memory.
