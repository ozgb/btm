"""Tests of notices.py: python3 tools/notices_test.py"""
import tempfile
import unittest
from pathlib import Path

import notices

LUA_H = "#endif\n\n/" + "*" * 78 + "\n* Copyright (C) 1994 Somebody.\n*\n* Do as you like.\n" + "*" * 78 + "/\n\n#endif\n"
OBJC = "https://github.com/madsmtm/objc2"
STANDARD = {"MIT": notices.MIT_BLANK + "\nstandard MIT", "Apache-2.0": "standard Apache"}


class Notices(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.dir = Path(d.name)
        self.vendor = self.dir / "vendor"
        for f in notices.WASI_FILES:
            self.write(self.vendor / "wasi-libc" / f, "text of " + f)
        self.write(self.vendor / "lua/lua.h", LUA_H)

    def write(self, path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def package(self, name, licence, files=None, **more):
        for f, text in (files or {}).items():
            self.write(self.dir / name / f, text)
        return {"id": name, "name": name, "version": "1.0.0", "license": licence, "source": notices.CRATES_IO,
                "manifest_path": str(self.dir / name / "Cargo.toml"), **more}

    def made(self, *packages):
        return notices.notices(packages, STANDARD, self.vendor)

    def entry(self, text, name):
        return text[text.index(f"\n{name} 1.0.0\n  Licence"):].strip().split("\n\n")[0]

    def test_texts_are_kept_once(self):
        text = self.made(self.package("a", "MIT", {"LICENSE": "Copyright A\nbe free"}),
                         self.package("b", "MIT", {"LICENSE-MIT": "Copyright A be  free\r\n", "src/part/LICENSE": "Copyright B"}))
        self.assertIn("Text: 1", self.entry(text, "a"))
        self.assertIn("Text: 1, 2", self.entry(text, "b"))
        self.assertEqual(text.count("be free"), 1)
        self.assertIn("Copyright B", text)

    def test_code_is_not_a_licence_file(self):
        text = self.made(self.package("a", "MIT", {"LICENSE": "Copyright A", "src/license.rs": "fn f() {}"}))
        self.assertNotIn("fn f()", text)

    def test_no_licence_file_takes_the_standard_text(self):
        text = self.made(self.package("a", "Zlib OR Apache-2.0 OR MIT", {"NOTICE": "a notice"}, authors=["Ann"]))
        entry = self.entry(text, "a")
        self.assertIn("standard text of Apache-2.0.", entry)
        self.assertIn("Authors: Ann", entry)
        self.assertIn("standard Apache", text)
        self.assertIn("a notice", text)

    def test_the_standard_mit_text_gets_its_copyright_notice(self):
        text = self.made(self.package("a", "MIT", repository=OBJC))
        self.assertIn("Copyright 2026 Mads Marquart\nstandard MIT", text)
        self.assertNotIn("<year>", text)
        for more in ({"repository": "https://example.com"}, {"authors": ["Ann"]}):
            with self.subTest(more), self.assertRaises(notices.Missing):
                self.made(self.package("a", "MIT", **more))

    def test_notices_in_source_files(self):
        text = self.made(self.package("a", "MIT", {
            "LICENSE": "Copyright A",
            "src/one.rs": "// Copyright 2001 One\n//\n// All of it.\n\n// not a notice\nfn f() {}\n",
            "src/two.rs": "/*\n * Copyright (c) Two\n */\nfn g() {}\n/// Prints the copyright line.\nfn h() {}",
            "three.xml": "<protocol><copyright>\n  Copyright © 2003 Three\n</copyright><interface/></protocol>",
            "tests/four.rs": "// Copyright 2004 Four\n"}))
        self.assertIn("Text: 1\n  Notices in its source files: 2, 3, 4", self.entry(text, "a"))
        self.assertIn(" Copyright 2001 One\n\n All of it.\n\n", text)
        for part in (" Copyright (c) Two\n", "Copyright © 2003 Three\n"):
            self.assertIn(part, text)
        for part in ("not a notice", "fn ", "copyright line", "Four", "<", "*/"):
            self.assertNotIn(part, text)
        with self.assertRaises(notices.Missing):
            self.made(self.package("b", "MIT", {"LICENSE": "B", "b.xml": "<!-- Copyright 2005 B, SPDX-License-Identifier: LGPL-2.1 -->"}))

    def test_a_folder_of_licences(self):
        text = self.made(self.package("a", "MIT OR Apache-2.0", {"LICENSES/MIT.txt": "Copyright A", "LICENSES/Apache-2.0.txt": "terms"}))
        self.assertNotIn("standard", self.entry(text, "a"))
        self.assertIn("Copyright A", text)

    def test_a_gpl_text_the_crate_does_not_name(self):
        files = {"LICENSE": "Copyright A", "part/COPYING.LIB": "   GNU LESSER GENERAL PUBLIC LICENSE\nterms"}
        with self.assertRaises(notices.Missing):
            self.made(self.package("a", "MIT", files))
        name = "wayland-protocols-plasma"
        text = self.made(self.package(name, "MIT", files))
        self.assertIn(f"unchanged:\n    https://static.crates.io/crates/{name}/{name}-1.0.0.crate", text)

    def test_no_licence_file_and_no_text_fails(self):
        for licence in ("ISC", "MIT AND ISC", "(MIT OR ISC) AND BSD-3-Clause", "MPL-2.0", None):
            with self.subTest(licence), self.assertRaises(notices.Missing):
                self.made(self.package("a", licence))

    def test_mpl_crates_say_where_their_source_is(self):
        mpl = {"LICENSE.txt": notices.MPL_TITLE + "\nits terms"}
        text = self.made(self.package("a", "MPL-2.0"), self.package("b", "MPL-2.0", mpl))
        for name in "ab":
            self.assertIn(f"https://static.crates.io/crates/{name}/{name}-1.0.0.crate", text)
        self.assertIn("standard text of MPL-2.0.", self.entry(text, "a"))
        self.assertEqual(text.count("its terms"), 1)
        with self.assertRaises(notices.Missing):
            self.made(self.package("c", "MPL-2.0", mpl, source="git+https://example.com/c"))

    def test_lua_and_wasi_libc(self):
        a = self.package("a", "MIT", {"LICENSE": "Copyright A"})
        text = self.made(a)
        self.assertIn("Copyright (C) 1994 Somebody.\n\nDo as you like.\n", text)
        for f in notices.WASI_FILES:
            self.assertIn("text of " + f, text)
        self.write(self.vendor / "lua/lua.h", "#endif\n")
        with self.assertRaises(notices.Missing):
            self.made(a)
        self.write(self.vendor / "lua/lua.h", LUA_H)
        (self.vendor / "wasi-libc/LICENSE").unlink()
        with self.assertRaises(notices.Missing):
            self.made(a)

    def test_only_what_the_build_holds(self):
        def dep(name, *kinds):
            return {"pkg": name, "dep_kinds": [{"kind": k} for k in kinds]}
        names = ("root", "own", "used", "both", "built", "tested")
        packages = [self.package(n, "MIT") for n in names]
        for p in packages[:2]:
            p["source"] = None
        deps = {"root": [dep("own", None), dep("built", "build"), dep("tested", "dev"), dep("both", "dev", None)], "own": [dep("used", None)]}
        meta = {"packages": packages, "resolve": {"root": "root", "nodes": [{"id": n, "deps": deps.get(n, [])} for n in names]}}
        self.assertEqual({p["name"] for p in notices.shipped(meta)}, {"used", "both"})
        with self.assertRaises(notices.Missing):
            self.made()


if __name__ == "__main__":
    unittest.main()
