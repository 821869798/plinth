#!/usr/bin/env python3
"""Record the inputs and generated files for the website's WASM bundle."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "site/public/wasm"
MANIFEST = OUTPUT / "manifest.json"
ASSETS = (
    "plinth_web.js",
    "plinth_web.d.ts",
    "plinth_web_bg.wasm",
    "plinth_web_bg.wasm.d.ts",
)
INPUT_PATHS = (
    ".cargo/config.toml",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "CHANGELOG.md",
    "CHANGELOG.zh-CN.md",
    "crates/",
    "docs/public/example/",
    "docs/public/example-zh/",
    "scripts/build-web.sh",
    "scripts/wasm-assets.py",
    ":!crates/plinth/",
    ":!crates/plinth-cli/",
    ":!crates/plinth-app/src/macos/",
    ":(exclude,glob)crates/**/snapshot/**",
    ":(exclude,glob)crates/**/testdata/**",
    ":(exclude,glob)crates/**/tests/**",
    ":(exclude,glob)crates/**/tests.rs",
)


def source_digest():
    listing = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--", *INPUT_PATHS],
        cwd=ROOT,
    )
    digest = hashlib.sha256()
    for name in sorted(set(listing.split(b"\0")) - {b""}):
        path = ROOT / name.decode("utf-8", errors="surrogateescape")
        if path.is_file():
            digest.update(name + b"\0")
            digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("source")
    commands.add_parser("check")
    commands.add_parser("write").add_argument("source_digest")
    args = parser.parse_args()
    source = source_digest()
    if args.command == "source":
        print(source)
        return

    manifest = {
        "source": source,
        "assets": {name: hashlib.sha256((OUTPUT / name).read_bytes()).hexdigest() for name in ASSETS},
    }
    if args.command == "write":
        if source != args.source_digest:
            sys.exit("WASM source files changed during the build. Run scripts/build-web.sh again.")
        MANIFEST.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    elif not MANIFEST.is_file() or json.loads(MANIFEST.read_text(encoding="utf-8")) != manifest:
        sys.exit("Website WASM assets are stale. Run scripts/build-web.sh and include its output.")


if __name__ == "__main__":
    main()
