---
title: Terminal emulation
description: What the terminal engine supports.
sidebar:
  order: 3
---

MokkaTerm draws the grid interpreted by the engine of Alacritty (`alacritty_terminal`).

- Cell grid, ANSI/VT sequences, 16 and 256 colours and **true colour**, cursor, wrapping and the alternate screen.
- Scrollback is configurable up to **10,000 lines**.
- UTF-8 text, combining characters and wide characters. A monospace Nerd Font is picked automatically when installed.
- Replies to cursor-position, colour and text-area-size queries; application cursor mode, focus reporting and bracketed paste when requested by the program.
- Keyboard: the [kitty keyboard protocol](https://sw.kovidgoyal.net/kitty/keyboard-protocol/) and xterm's `modifyOtherKeys` when a program asks for them, so combinations such as `Shift-Enter`, `Ctrl-Enter` or `Ctrl-Tab` reach programs that tell them apart (Claude Code, Neovim, Helix, fish, vim). Without them the legacy xterm encoding is used: modifiers on cursor and function keys are kept (`Ctrl-Right` is `CSI 1;5C`), `Shift-Tab` is `CSI Z`, and `Shift-Enter` is a plain Enter, as in other terminals.
- Mouse reporting, with `Shift` to bypass it. See [Selection, copy and paste](../../guides/copy-and-paste/).
- OSC 52 clipboard **write**, never read.
- On macOS the **BEL** character bounces the Dock icon when the app is inactive. Try it with `printf '\a'`. A program must actually send BEL: an external notification, such as one configured in Codex, is not intercepted.

## Cursor and clearing

Programs choose the cursor shape with DECSCUSR (`CSI n SP q`): block, underline or bar, as editors do for their insert mode. The blinking variants are drawn without blinking.

`Cmd-K` (`Ctrl-Shift-K` on Linux) clears the screen and the scrollback, keeping the line being typed. With [shell integration](../configuration/) a prompt of several lines stays whole; without it only the cursor's line is kept. Full-screen programs are left alone.

## Shells and processes

Commands are run by your shell or the system, not reimplemented: `ls`, `cd`, `git` and `ssh` work when available. Pane sessions run on a real PTY with job control, signals, resize and child processes. MokkaTerm is meant to work with Oh My Zsh, Oh My Posh, Starship, Powerlevel10k and Nerd Fonts when you have them installed.

When a pane or tab closes, or the app quits, everything that belongs to the shell's session is ended: background jobs, programs that ignore the hangup and anything left running after the shell exited. They get `SIGHUP` (and `SIGCONT`, so stopped jobs see it), and whatever is still alive 0.6 seconds later gets `SIGKILL`. A process is only touched if it is in the shell's session or descends from the shell, and its start time is checked so a reused process id is never hit. A daemon that deliberately started its own session and is not a descendant is left alone.

## Notifications from programs

`OSC 9` (`ESC ] 9 ; message BEL`) and `OSC 777` (`ESC ] 777 ; notify ; title ; body BEL`) ask for a notification. They are shown as described in [Notifications](../../guides/settings/#notifications) when the pane is not the one you are looking at. Control characters are removed and the text is cut to 200 characters.
