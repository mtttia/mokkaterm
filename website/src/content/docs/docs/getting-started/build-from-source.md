---
title: Build from source
description: Compile and run MokkaTerm with Cargo.
sidebar:
  order: 3
---

You need a Rust toolchain with **edition 2024** support and Cargo. On macOS you also need Xcode and its command-line tools, because the GPUI setup compiles shaders at runtime. On Linux you need the system dependencies for GPUI's Wayland and X11 backends.

From the repository root:

```sh
cargo build --workspace
cargo run -p mokkaterm
```

The configured shell (or the system default) opens on start. The first run can take a while while dependencies compile.

## Package the macOS app

```sh
cargo build --release -p mokkaterm
scripts/package-macos.sh <version>
```

The `.app`, `.dmg` and `.zip` end up in `dist/`.

## Checks

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The tests cover terminal parsing and replies, configuration, real PTYs, layout and shortcuts. Some tests are manual or need locally installed tools. Automated checks do not replace trying the GUI, keyboard combinations, the IME and the different Linux backends by hand.
