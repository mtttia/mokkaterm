---
title: Updates and privacy
description: How the signed update check works and what MokkaTerm sends.
sidebar:
  order: 4
---

At launch and then once a day, MokkaTerm checks whether a newer release exists. It downloads only two static files from the latest stable release, from `github.com/mtttia/mokkaterm/releases/latest/download/`:

- `latest.json`: version, links and checksum;
- `latest.json.minisig`: the signature.

It sends **no identifiers and no data about your machine**. The manifest is used only if its signature is valid for the public key embedded in the app (`crates/update/minisign.pub`) and the links point to the project repository. A version equal to or older than the one running is ignored. If a newer one is found the status bar shows "Update X.Y.Z available" and a click opens the release page. Failed checks show no errors. Installing an update is manual.

In **Settings → General → Updates** you can turn the automatic check on or off (`[updates] check`). **Settings → About** shows the running version and runs the check by hand with **Check now**. Debug builds do not check on their own.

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
