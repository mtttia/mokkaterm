#!/usr/bin/env python3
"""Write dist/latest.json, the update manifest the app checks.

Usage: scripts/update-manifest.py <version> [dist-dir]

The manifest lists the macOS archive of the release with its SHA-256 and size.
The release pipeline signs it (latest.json.minisig); the app trusts it only
when the signature matches the public key compiled into the binary
(crates/update/minisign.pub).
"""
import hashlib
import json
import pathlib
import re
import sys

REPOSITORY = "mtttia/mokkaterm"  # the app only follows links into this repository


def main() -> None:
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    version = sys.argv[1]
    dist = pathlib.Path(sys.argv[2] if len(sys.argv) == 3 else "dist")
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        sys.exit(f"version must be MAJOR.MINOR.PATCH, got {version!r}")
    archive = dist / f"MokkaTerm-{version}-macos-arm64.zip"
    if not archive.is_file():
        sys.exit(f"missing {archive}")
    data = archive.read_bytes()
    base = f"https://github.com/{REPOSITORY}/releases"
    manifest = {
        "version": version,
        "notes_url": f"{base}/tag/v{version}",
        "assets": {
            "macos-arm64": {
                "url": f"{base}/download/v{version}/{archive.name}",
                "sha256": hashlib.sha256(data).hexdigest(),
                "size": len(data),
            }
        },
    }
    (dist / "latest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"wrote {dist / 'latest.json'}")


if __name__ == "__main__":
    main()
