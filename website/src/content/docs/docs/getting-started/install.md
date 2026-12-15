---
title: Install MokkaTerm
description: Download the macOS build, get past Gatekeeper on first launch and verify the download.
sidebar:
  order: 1
---

MokkaTerm ships prebuilt for **macOS 13 or later on Apple Silicon** (M1 and newer). Intel Macs are not supported by the releases.

Every push to `main` publishes a new stable release (`v0.2.0`, `v0.2.1`, …) on the [Releases page](https://github.com/mtttia/mokkaterm/releases).

## Steps

1. Download `MokkaTerm-<version>-macos-arm64.dmg` from the latest release, open it and drag **MokkaTerm** onto the **Applications** folder shown in the installer window. A `.zip` with the bare app is published too.
2. The app is **not signed or notarized**, so macOS blocks the first launch. Remove the quarantine attribute:

   ```sh
   xattr -d com.apple.quarantine /Applications/MokkaTerm.app
   ```

   or open **System Settings → Privacy & Security** and press **Open Anyway** after the first attempt.
3. Optional: verify the download from the folder that holds the files:

   ```sh
   shasum -a 256 -c MokkaTerm-<version>-macos-arm64.sha256
   ```

## Where things live

Settings are stored in `~/Library/Application Support/mokkaterm/config.toml`. If the file does not exist the app uses its defaults and does not create one. See [Configuration](../../reference/configuration/).

## Other platforms

Linux builds from source but has not been tested; Windows is out of scope for now. See [Status and roadmap](../../project/status-and-roadmap/) and [Build from source](../build-from-source/).
