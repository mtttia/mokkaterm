---
title: Status and roadmap
description: What works today, what is known to be incomplete and what comes next.
sidebar:
  order: 2
---

MokkaTerm is an **experimental prototype**. Treat what follows as the honest state of the project.

## What is supported

- **macOS on Apple Silicon**, with prebuilt releases. This is the only tested platform.
- Linux (x86_64 and ARM64, Wayland and X11) is a goal and builds from source, but it is **untested**.
- Windows is not in the initial scope.

## Known limits

- The app is **not signed or notarized**; see [Install](../../getting-started/install/).
- Closing a pane ends everything in its session and the shell's descendants. A daemon that deliberately started its own session is left alone.
- Finished Claude Code and Codex tasks are detected by watching the pane's processes and output, so it is a heuristic: a task that pauses its output for more than 3 seconds can be reported early.
- Tabs, pane names and layout last for the session and are not restored after a restart. A serialisable workspace model exists in the code, but the interface does not expose workspace management yet.
- The interface is English only.
- Floating or stacked panes, detach/reattach and plugins are future work.

## Roadmap, in the planned order

These are development goals, not part of the current version.

1. **Plugin support:** an extension system to add features to MokkaTerm.
2. **Linux and Windows:** improve and validate the Linux experience, then add Windows in a later phase.

## Project specification

The goals and constraints behind the design are in [`docs/project.md`](https://github.com/mtttia/mokkaterm/blob/main/docs/project.md) in the repository.
