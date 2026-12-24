"""Tests of mod_store.py: python3 tools/mod_store_test.py"""
import hashlib
import json
import tempfile
import unittest
from pathlib import Path

import mod_store


class Fix(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.mod = Path(self.dir.name) / "mod"
        self.mod.mkdir()

    def fixed(self, files, digests, extra=""):
        for name, text in files.items():
            (self.mod / name).write_text(text)
        parts = ", ".join(f'{{"kind": "lua", "digest": "{d}",  "name": "{n}"}}' for n, d in zip(files, digests))
        (self.mod / "mod.json").write_text(f'{{"name": "M"{extra},\n "parts": [{parts}]}}\n')
        mod_store.add(Path(self.dir.name) / "store", self.mod, True)
        return (self.mod / "mod.json").read_text()

    def test_parts_of_one_digest_get_their_own(self):
        old = hashlib.sha256(b"a").hexdigest()
        text = self.fixed({"a.lua": "a", "b.lua": "b", "c.lua": "c"}, [old, old, old])
        got = {p["name"]: p["digest"] for p in json.loads(text)["parts"]}
        self.assertEqual(got, {n: hashlib.sha256(n[:1].encode()).hexdigest() for n in ("a.lua", "b.lua", "c.lua")})

    def test_the_rest_of_the_manifest_stays(self):
        text = self.fixed({"a.lua": "a"}, ["0"], ', "description": "0 \\"digest\\": 0"')
        self.assertEqual(text.replace(hashlib.sha256(b"a").hexdigest(), "0"), '{"name": "M", "description": "0 \\"digest\\": 0",\n "parts": [{"kind": "lua", "digest": "0",  "name": "a.lua"}]}\n')

    def test_a_part_without_a_digest_gets_one_first(self):
        (self.mod / "a.lua").write_text("a")
        (self.mod / "b.lua").write_text("b")
        a, b = (hashlib.sha256(t).hexdigest() for t in (b"a", b"b"))
        text = '{"name": "M", "parts": [%s\n  {"kind": "lua", "name": "a.lua"}, {"name": "b.lua", "digest": "%s"}]}'
        (self.mod / "mod.json").write_text(text % ("", "0"))
        with self.assertRaises(SystemExit):
            mod_store.add(Path(self.dir.name) / "store", self.mod, False)
        mod_store.add(Path(self.dir.name) / "store", self.mod, True)
        want = (text % ("", b)).replace('{"kind"', '{"digest": "%s", "kind"' % a)
        self.assertEqual((self.mod / "mod.json").read_text(), want)

    def test_a_readme_is_not_stored(self):
        (self.mod / "README.md").write_text("read me")
        text = self.fixed({"a.lua": "a"}, ["0"], ', "readme": "README.md"')
        self.assertEqual(json.loads(text)["readme"], "README.md")
        stored = {p.name for p in (Path(self.dir.name) / "store").rglob("*") if p.is_file()}
        self.assertEqual(stored, {hashlib.sha256(b).hexdigest() for b in (b"a", text.encode())})


if __name__ == "__main__":
    unittest.main()
