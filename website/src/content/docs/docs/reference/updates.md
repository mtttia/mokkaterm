---
title: Updates and privacy
description: How the signed update check and the in-place install work, and what MokkaTerm sends.
sidebar:
  order: 4
---

At launch and then once a day, MokkaTerm checks whether a newer release exists. To check, it downloads only two static files from the latest stable release, from `github.com/mtttia/mokkaterm/releases/latest/download/`:

- `latest.json`: version, links and checksum;
- `latest.json.minisig`: the signature.

It sends **no identifiers and no data about your machine**. The manifest is used only if its signature is valid for the public key embedded in the app (`crates/update/minisign.pub`) and the links point to the project repository. A version equal to or older than the one running is ignored. Failed checks show no errors.

## Installing an update (macOS)

When a newer release is found, MokkaTerm downloads its `.zip` in the background to `~/Library/Caches/mokkaterm/updates`. The archive is used only if its size and SHA-256 match the signed manifest, and if it holds MokkaTerm (`io.github.mtttia.mokkaterm`) at the announced version. The status bar then shows "Update X.Y.Z ready · Install". From there:

- **Install now** (in the status bar or in **Settings → About**) asks for confirmation first, because MokkaTerm closes: every tab and pane is closed and everything running in them is stopped. After the install the new version opens on its own.
- **Install downloaded updates when you quit** (on by default, `[updates] install_on_quit`): if you keep working, the update is installed when MokkaTerm closes and the new version opens at the next launch.

The install replaces `MokkaTerm.app` with two renames in its own folder: if the second fails, the old bundle is put back. Because the app downloads the archive itself, the new version is not quarantined and needs no `xattr` step.

A copy cannot update itself, and links to the release page instead, when it does not run from `MokkaTerm.app`, when macOS runs it from a temporary location (opened from the disk image, or still quarantined: move it to Applications and open it from there), or when its folder is not writable by your user.

MokkaTerm is not signed with an Apple Developer ID, so macOS may forget the privacy permissions given to the terminal (such as Full Disk Access) after each update; grant them again in **System Settings → Privacy & Security**.

In **Settings → General → Updates** you can turn the automatic check on or off (`[updates] check`) and choose whether to install when quitting. **Settings → About** shows the running version, runs the check by hand with **Check now**, and shows the download and install state. Debug builds do not check on their own.

## For maintainers

The signing key is an unencrypted minisign secret key file stored as the repository secret `MINISIGN_SECRET_KEY`:

```sh
gh secret set MINISIGN_SECRET_KEY < minisign.key
```

Without that secret the release pipeline stops before building. Generate a key with:

```sh
rsign generate -W --unencrypted -p crates/update/minisign.pub -s minisign.key
```

Changing the key requires a new release, because installed apps carry the old public key.
