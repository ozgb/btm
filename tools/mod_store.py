#!/usr/bin/env python3
"""Puts mods into a mod store and prints the digest of each (specs/mods.md, section 4.2).

usage: python3 -I tools/mod_store.py STORE MOD_FOLDER...

A mod's folder holds its mod.json and the files its parts name. A part whose digest is not its file's, or that has none, is an
error, with the right digest; with --fix before STORE the mod.json is corrected instead.
"""
import hashlib
import json
import re
import sys
from pathlib import Path


def put(store, data):
    digest = hashlib.sha256(data).hexdigest()
    at = store / "blobs" / digest[:2] / digest
    at.parent.mkdir(parents=True, exist_ok=True)
    # a file that is there already is left alone: a running btm may hold it open, which on Windows refuses a write
    if not (at.is_file() and at.read_bytes() == data):
        at.write_bytes(data)
    return digest


def set_digests(manifest, digests):
    """The manifest's text with its parts' digests, in order, and nothing else changed. A part without one gets the key first."""
    text = manifest.decode()
    at = re.search(r'"parts"\s*:\s*\[', text).end()
    for digest in digests:
        start = text.index("{", at)
        part, at = json.JSONDecoder().raw_decode(text, start)
        places = [m.span(1) for m in re.finditer(r'"digest"\s*:\s*"([^"]*)"', text[start:at])]
        if len(places) != ("digest" in part):
            sys.exit("mod.json: its parts have a digest key that is not a part's: correct the digests by hand")
        length = len(text)
        if places:
            (a, b) = places[0]
            text = text[: start + a] + digest + text[start + b :]
        else:
            text = text[: start + 1] + f'"digest": "{digest}", ' + text[start + 1 :]
        at += len(text) - length
    return text.encode()


def add(store, folder, fix):
    manifest = (folder / "mod.json").read_bytes()
    digests = []
    for part in json.loads(manifest).get("parts", []):
        name = part.get("name") or part.get("path")
        digest = put(store, (folder / name.replace("\\", "/")).read_bytes())
        digests.append(digest)
        if digest == part.get("digest"):
            continue
        if not fix:
            sys.exit(f"{folder}/mod.json: {name} is {digest}")
    if fix and digests:
        manifest = set_digests(manifest, digests)
        (folder / "mod.json").write_bytes(manifest)
    return put(store, manifest)


def main(args):
    fix = args[:1] == ["--fix"]
    args = args[fix:]
    if len(args) < 2:
        sys.exit(__doc__)
    for folder in map(Path, args[1:]):
        print(add(Path(args[0]), folder, fix))


if __name__ == "__main__":
    main(sys.argv[1:])
