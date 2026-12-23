#!/usr/bin/env python3
"""Write the licences and notices of the outside code in a build of btm-playtest.

usage: notices.py --out FILE TARGET...

TARGET is a Rust target the build is for, such as x86_64-unknown-linux-gnu; a
macOS build has two. The file has:
  - where the source of the MPL-2.0 crates is, for the versions used, and of
    the LGPL parts of a crate;
  - every crate from outside that playtest/Cargo.lock puts in the build, its
    licence, the licence files of its package and the copyright notices in the
    comments of its source files, each text once;
  - the notices of Lua and wasi-libc, which lua/build.sh compiles (their
    submodules must be there: git submodule update --init).
Crates that only the build or the tests use are left out. The notices of the
Rust standard library are a file of the toolchain, which release.yml copies.

A package without a licence file gets a standard text, from the toolchain or
from another crate of the build, for the licence its Cargo.toml names. The MIT text
needs a copyright notice, which comes from COPYRIGHT below. A licence of the GPL
family in a package whose Cargo.toml does not name it needs an entry in
COPYLEFT_PARTS.

Exit status: 0 written, 1 something has no licence, no text or no source.
"""
import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
LICENCE_FILE = re.compile(r"(licen[cs]es?|copying|copyright|notice|unlicense)([-_.].*)?$", re.I)
CODE = (".rs", ".c", ".h", ".py")
# Where a package may have notices of its own beside its licence files: what is compiled, and the XML that code is made from.
SOURCES = (".rs", ".c", ".h", ".s", ".xml")
NOT_BUILT = ("tests", "test", "examples", "benches", "fuzz")
COMMENT = re.compile(r"/\*.*?\*/|(?:^[ \t]*//[^\n]*(?:\n|\Z))+|<copyright>.*?</copyright>|<!--.*?-->", re.S | re.M)
NOTICE = re.compile(r"copyright\b.{0,20}?(\d{4}|\(c\)|©)|SPDX-FileCopyrightText", re.I | re.S)
MARKS = re.compile(r"^\s*(/\*+!?|\*+/|\*(?!\*)|//[/!]?|<!--|<copyright>(<!\[CDATA\[)?)|(\*+/|-->|(\]\]>)?\s*</copyright>)\s*$")
LICENCE_FOLDER = re.compile(r"licen[cs]es?$", re.I)
# The licence to use a crate under when it has no file of its own, the first one its expression offers. MIT is last: its text is
# nothing without a copyright notice.
STANDARD = ("Apache-2.0 WITH LLVM-exception", "Apache-2.0", "MPL-2.0", "MIT")
MIT_BLANK = "Copyright (c) <year> <copyright holders>"
# The copyright notices of the MIT crates whose packages have no licence file, by repository.
COPYRIGHT = {
    # LICENSE.txt up to objc2 0.5, LICENSE-MIT.txt now
    "https://github.com/madsmtm/objc2": "Copyright (c) Steven Sheldon\nCopyright 2026 Mads Marquart",
    # the repository has no notice: its author, from Cargo.toml
    "http://github.com/SSheldon/rust-dispatch": "Copyright (c) Steven Sheldon",
}
GPL_TITLE = re.compile(r"\s*GNU (LESSER |LIBRARY |AFFERO )?GENERAL PUBLIC LICENSE", re.I)
# What is under a licence of the GPL family in a crate whose Cargo.toml does not say so.
COPYLEFT_PARTS = {
    "wayland-protocols-plasma": "Its code is generated from the descriptions of KDE's Wayland protocols in its package. The one that\n"
                                "    btm-playtest's window library uses, blur.xml (by Martin Gräßlin and Marco Martin), is under\n"
                                "    LGPL-2.1-or-later. The package has it, unchanged:",
}
MPL_TITLE = "Mozilla Public License Version 2.0"
WASI_FILES = ("LICENSE", "LICENSE-MIT", "libc-top-half/musl/COPYRIGHT", "libc-bottom-half/cloudlibc/LICENSE")


class Missing(Exception):
    """A notice the file must have cannot be made."""


def run(*cmd):
    r = subprocess.run(cmd, cwd=ROOT, capture_output=True)
    if r.returncode:
        raise Missing(f"{' '.join(cmd)} failed:\n{r.stderr.decode(errors='replace')}")
    return r.stdout.decode()


def read(path):
    try:
        text = path.read_bytes().decode("utf-8", errors="replace")
    except OSError as e:
        raise Missing(f"cannot read {path}: {e}")
    text = "\n".join(l.rstrip() for l in text.lstrip("\ufeff").splitlines()).strip("\n")
    if not text:
        raise Missing(f"{path} is empty")
    return text


def shipped(meta):
    """The packages from outside that the root package's build holds."""
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    todo, seen = [meta["resolve"]["root"]], set()
    while todo:
        i = todo.pop()
        if i not in seen:
            seen.add(i)
            # a normal dependency has the kind null
            todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    return [packages[i] for i in seen if packages[i]["source"]]


def licence_files(package):
    folder = Path(package["manifest_path"]).parent
    found = {f for f in folder.rglob("*") if f.suffix not in CODE and f.is_file()
             and (LICENCE_FILE.match(f.name) or LICENCE_FOLDER.match(f.parent.name))}
    if package.get("license_file"):
        found.add(folder / package["license_file"])
    return sorted(found, key=lambda f: f.relative_to(folder).as_posix())


def source_notices(package):
    """The comments of a package's source files that hold a copyright notice, without their comment marks."""
    folder = Path(package["manifest_path"]).parent
    found = {}
    for f in sorted(folder.rglob("*")):
        if f.suffix.lower() in SOURCES and f.relative_to(folder).parts[0] not in NOT_BUILT and f.is_file():
            text = f.read_bytes().decode("utf-8", errors="replace").replace("\r\n", "\n")
            for comment in COMMENT.findall(text) if "opyright" in text else ():
                if NOTICE.search(comment):
                    lines = [MARKS.sub("", l).rstrip() for l in comment.split("\n")]
                    found.setdefault("\n".join(lines).strip("\n"))
    return list(found)


def choices(expression):
    """The licences an expression offers, or none when it asks for several at once."""
    if re.search(r"\bAND\b|[()]", expression):
        return []
    return [c.strip() for c in re.split(r"\bOR\b|/", expression)]


class Texts:
    """Licence texts, each kept once, whatever its line breaks, and known by its number."""

    def __init__(self):
        self.numbers, self.texts = {}, []

    def add(self, text):
        key = " ".join(text.split())
        if key not in self.numbers:
            self.texts.append(text)
            self.numbers[key] = len(self.texts)
        return self.numbers[key]


def toolchain_texts():
    folder = Path(run("rustc", "--print", "sysroot").strip()) / "share/doc/rust/licenses"
    apache = read(folder / "Apache-2.0.txt")
    return {
        "MIT": read(folder / "MIT.txt"),
        "Apache-2.0": apache,
        "Apache-2.0 WITH LLVM-exception": apache + "\n\n" + read(folder / "LLVM-exception.txt"),
    }


def source_address(p):
    if p["source"] != CRATES_IO:
        raise Missing(f"{p['name']} {p['version']} is not from crates.io: say where its source is")
    return f"https://static.crates.io/crates/{p['name']}/{p['name']}-{p['version']}.crate"


def mpl_sources(packages):
    return [f"  {p['name']} {p['version']}\n    {source_address(p)}" for p in packages if "MPL" in (p["license"] or "")]


def copyleft_sources(packages):
    lines = []
    for p in packages:
        if "GPL" not in (p["license"] or "") and (any(GPL_TITLE.match(read(f)) for f in licence_files(p))
                                                  or any("GPL" in n for n in source_notices(p))):
            if p["name"] not in COPYLEFT_PARTS:
                raise Missing(f"{p['name']} {p['version']} ({p['license']}) holds a licence of the GPL family: a person must look at what it covers")
            lines.append(f"  {p['name']} {p['version']}\n    {COPYLEFT_PARTS[p['name']]}\n    {source_address(p)}")
    return lines


def standard_text(package, licence, standard):
    text = standard[licence]
    if licence == "MIT":
        if package.get("repository") not in COPYRIGHT or MIT_BLANK not in text:
            raise Missing(f"{package['name']} {package['version']} has no licence file, and its MIT text no copyright notice: add it to COPYRIGHT")
        text = text.replace(MIT_BLANK, COPYRIGHT[package["repository"]])
    return text


def crate_entries(packages, texts, standard):
    entries = []
    for p in packages:
        name = f"{p['name']} {p['version']}"
        files = licence_files(p)
        lines = [name, f"  Licence: {p['license'] or 'see its text'}"]
        if p.get("repository"):
            lines.append(f"  Repository: {p['repository']}")
        # a NOTICE or COPYRIGHT alone is not the licence
        if any(re.match("licen|copying|unlicen", f.name, re.I) or LICENCE_FOLDER.match(f.parent.name) for f in files) or p.get("license_file"):
            numbers = dict.fromkeys(texts.add(read(f)) for f in files)
        else:
            offered = choices(p["license"] or "")
            licence = next((s for s in STANDARD if s in offered and s in standard), None)
            if not licence:
                raise Missing(f"{name} ({p['license']}) has no licence file, and there is no standard text for it")
            if p.get("authors"):
                lines.append(f"  Authors: {', '.join(p['authors'])}")
            lines.append(f"  Its package has no licence file. This is the standard text of {licence}.")
            numbers = dict.fromkeys([texts.add(standard_text(p, licence, standard))] + [texts.add(read(f)) for f in files])
        lines.append(f"  Text: {', '.join(map(str, numbers))}")
        extra = [n for n in dict.fromkeys(texts.add(n) for n in source_notices(p)) if n not in numbers]
        if extra:
            lines.append(f"  Notices in its source files: {', '.join(map(str, extra))}")
        entries.append("\n".join(lines))
    return entries


def lua_notice(header):
    """Lua's notice, which its repository has only at the end of lua.h."""
    m = re.search(r"/\*{10,}\n(\* Copyright \(C\).*?)\n\*{10,}/", header, re.S)
    if not m:
        raise Missing("lua.h has no copyright notice at its end")
    return "\n".join(l[1:].removeprefix(" ") for l in m[1].split("\n"))


def notices(packages, standard, vendor):
    packages = sorted(packages, key=lambda p: (p["name"], p["version"]))
    if not packages:
        raise Missing("the build has no crates from outside")
    texts = Texts()
    mpl = next((t for p in packages for t in map(read, licence_files(p)) if p["license"] == "MPL-2.0" and t.startswith(MPL_TITLE)), None)
    entries = crate_entries(packages, texts, {**standard, **({"MPL-2.0": mpl} if mpl else {})})
    c_code = [
        "Lua, in the Lua runtime for mods\n  https://github.com/lua/lua\n  Text: %d" % texts.add(lua_notice(read(vendor / "lua/lua.h"))),
        "wasi-libc, in the Lua runtime for mods\n  https://github.com/WebAssembly/wasi-libc\n  Text: %s"
        % ", ".join(str(texts.add(read(vendor / "wasi-libc" / f))) for f in WASI_FILES),
    ]
    parts = ["btm-playtest is under the MIT licence in LICENSE. It also holds the code of others, listed here with its licences.\n"
             "Each entry gives the numbers of its texts, which are at the end."]
    sources = mpl_sources(packages)
    if sources:
        parts.append(heading("Source code of the MPL-2.0 crates") + "\n\nThese crates are under the Mozilla Public License 2.0 and are used "
                     "unchanged. Their source code is\nat these addresses (each file is a .tar.gz archive):\n\n" + "\n".join(sources))
    sources = copyleft_sources(packages)
    if sources:
        parts.append(heading("Parts of crates under the LGPL") + "\n\nEach address is of a .tar.gz archive.\n\n" + "\n".join(sources))
    parts.append(heading("Rust crates") + "\n\n" + "\n\n".join(entries))
    parts.append(heading("Other code") + "\n\n" + "\n\n".join(c_code))
    parts += [heading(f"Text {n}") + "\n\n" + t for n, t in enumerate(texts.texts, 1)]
    return "\n\n\n".join(parts) + "\n"


def heading(title):
    return "=" * 80 + "\n" + title + "\n" + "=" * 80


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--out", required=True, type=Path)
    ap.add_argument("targets", nargs="+", metavar="TARGET")
    a = ap.parse_args(argv)
    try:
        found = {}
        for t in a.targets:
            # --features mods, as release.yml builds it
            meta = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1", "--features", "mods",
                                  "--filter-platform", t, "--manifest-path", "playtest/Cargo.toml"))
            found.update((p["id"], p) for p in shipped(meta))
        text = notices(found.values(), toolchain_texts(), ROOT / "lua/vendor")
    except Missing as e:
        print(f"notices: {e}", file=sys.stderr)
        return 1
    a.out.write_text(text, encoding="utf-8", newline="\n")
    print(f"{a.out}: {len(found)} crates")
    return 0


if __name__ == "__main__":
    sys.exit(main())
