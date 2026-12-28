#!/usr/bin/env python3
"""docs/modding-reference.md against the code: the functions, fields, callbacks and hooks that scripts and shaders have must all be in it, with
nothing else. Its list of changes, which is specs/lua.md's too, is made here, and so are its tables of the fields of Read, and those of
specs/lua-read.md.

usage: python3 -I tools/modding_reference.py            writes the lists that are made here, and checks the rest
       python3 -I tools/modding_reference.py --check    checks all of it and writes nothing
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PAGE = "docs/modding-reference.md"
LUA_SPEC = "specs/lua.md"
READ_SPEC = "specs/lua-read.md"
# the list of changes, which core/src/mods/change_test.rs holds against btm's kinds
CHANGES = "lua/src/change_kinds.h"


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


def body(text, start, end="\n}\n"):
    """The code from `start` to the first `end` after it."""
    at = text.index(start)
    return text[at : text.index(end, at)]


def shared_functions():
    """The globals that both runtimes make beside Lua's own."""
    return set(re.findall(r'lua_setglobal\(L, "(\w+)"\)', body(read("lua/src/state.h"), "static void open_require(")))


def match_functions():
    c = body(read("lua/src/api.c"), "void open_api(") + body(read("lua/src/read.c"), "void open_read(")
    names = {f"{t}[]" for t in re.findall(r'defs\(L, "(\w+)"', c)} | {"Mod.index"}
    for entries, table in re.findall(r"static const luaL_Reg \w+\[\] = \{(.*?)\};.*?lua_setglobal\(L, \"(\w+)\"\)", c, re.S):
        names |= {f"{table}.{n}" for n in re.findall(r'\{"(\w+)"', entries)}
    return names | shared_functions()


def client_functions():
    names = body(read("core/src/play/client/api.rs"), "pub const NAMES", "\n];")
    names = {n.rstrip("=") for n in re.findall(r'^    \("([\w.]+(?:\[\]|=)?)", ', names, re.M) if not n.startswith("Prelude.")}
    in_lua = re.findall(r"^function (\w+\.\w+)\(", read("core/src/play/client/prelude.lua"), re.M)
    return {"Client.on"} | shared_functions() | names | set(in_lua)


def callbacks():
    return set(re.findall(r'"(\w+)"', re.search(r"events\[\] = \{(.*?)\}", read("lua/client/client.c")).group(1)))


def shader_names():
    code, shapes = read("host-window/src/render/inputs.wgsl"), read("host-window/src/render/shapes.wgsl")
    pictures = read("host-window/src/render/pictures.wgsl")
    names = set(re.findall(r"^(?:fn|const) (btm_\w+|BTM_\w+)", code + shapes + pictures, re.M)) - {"btm_pixel", "btm_place"}
    names |= set(re.findall(r"^struct (Btm\w+)", shapes, re.M)) - {"BtmSent"}
    view = re.findall(r"^    (\w+):", body(code, "struct BtmView {", "\n}\n"), re.M)
    return names | {f"btm_view.{f}" for f in view if not f.startswith("btm_")}


def fields():
    """The columns or fields of each function that gives a table of them, by its name in the page."""
    api = read("core/src/play/client/api.rs")
    out = {}
    for f in ["units", "contacts", "projectiles", "explosions", "features", "orders", "players"]:
        out[f"View.{f}"] = set(re.findall(r'\("(\w+)", (?:false|true), ', body(api, f"\nfn {f}(")))
    for f, name in [("unit_def", "UnitDefs[]"), ("weapon_def", "WeaponDefs[]"), ("feature_def", "FeatureDefs[]"), ("ui_state", "UI.state")]:
        code = body(api, f"\nfn {f}(")
        out[name] = set(re.findall(r'(?:key\(|^\s+\()"(\w+)"', code, re.M))
        for listed in re.findall(r'name\) in \[("[^\]]*)\]', code):
            out[name] |= set(re.findall(r'"(\w+)"', listed))
        if "custom(h," in code:
            out[name].add("custom")
    return out


def hooks():
    points = re.findall(r'Point \{ name: "(\w+)", kind: Kind::(\w+), fixed: (\d+), item: (\d+), subject: (\d+)', read("core/src/mods/hooks.rs"))
    return {n: (kind, int(fixed), int(item), int(subject)) for n, kind, fixed, item, subject in points}


def shown(rest):
    """A field's type as the tables write it, from what stands after its offset in the list."""
    word = re.match(r"\w+", rest).group()
    inside = re.match(r"\w+\(([^)]*)\)", rest)
    given = inside.group(1).split(", ") if inside else []
    if word in ("LIST", "UP_TO"):
        length, item = re.match(r"\w+\((\d+), (.*)", rest).groups()
        return f"{'up to ' * (word == 'UP_TO')}{length} of {shown(item)}"
    if word == "INT":
        return f"{given[0]} to {given[1]}"
    if word == "BITS":
        return "bits" if given[0] == "-1" else f"bits of {int(given[0], 0):#x}"
    if word == "PIECE":
        return "piece" + " or -1" * (given[1] == "-1")
    return {"WHOLE": "integer", "FLAG": "flag", "ANGLE": "angle", "NUMBER": "number", "FIXED": "fixed", "POINT": "point", "TEXT": "text",
            "UNIT": "unit", "UNIT_OR_NONE": "unit", "UNIT_NUMBER": "unit or -1", "TYPE": "unit type", "TYPES": "unit types"}[word]


def changes():
    out = []
    for line in read(CHANGES).split("*/", 1)[1].splitlines():
        entry = re.fullmatch(r"(\w+)\((.*)\)", line)
        if not entry:
            continue
        what, inside = entry.groups()
        if what == "FIELD":
            name, _, rest = inside.split(", ", 2)
            name = name.split(".")[-1]
            if rest == "FILLED":
                out[-1][2].append(f"({name})")
            else:
                left_out = rest == "UNIT_OR_NONE" or re.search(r", (MAY|SETS\(.*\))$", rest)
                out[-1][2].append(f"{name}{'?' if left_out else '*' if ', WITH(' in rest else ''}: {shown(rest)}")
        else:
            name, number, _, *why = inside.split(", ", 3)
            out.append((number, name, [f"not for scripts: {why[0][1:-1]}"] if why else []))
    return "| Number | Change | Fields |\n| --- | --- | --- |\n" + "".join(f"| {n} | `{k}` | {', '.join(f) or 'none'} |\n" for n, k, f in out)


# how specs/lua-read.md, section 4, names each kind of lua/src/read_fields.h; {a} is the entry's argument
KINDS = {
    "U8": "u8", "U16": "u16", "I16": "i16", "I32": "i32", "F32": "f32", "F64": "f64", "FIX": "fixed", "YES8": "not 0", "YESF": "not 0.0",
    "FLAG": "bit {a}", "BITS2": "bits {a} and {b}", "BITS3": "bits {a} to {c}", "AIR": "air", "TEXT": "text {a}", "UNIT": "unit", "UNITID": "unit number",
    "TYPE": "type", "TYPES": "types", "WEAPON": "weapon", "ARM": "weapon or none", "FEATURE": "feature type", "PLAYER": "player", "PIECE": "piece",
    "PLAYERS": "players", "MOTION": "motion", "INFO": "info", "SLOT_UNIT": "aimed unit", "SLOT_PLACE": "aimed place", "ORDER_NAME": "order name",
    "ORDER_TYPE": "ordered type", "ORDER_COUNT": "ordered count", "CELL_FEATURE": "cell's feature", "CELL_UNITS": "square's units", "PLACE": "place {a}",
    "FEATURE_OWNER": "owner", "FEATURE_DAMAGE": "damage", "FEATURE_BURNS": "burning",
}


def read_fields():
    """The fields of Read, by its functions in the list's order."""
    out = {}
    line = r'^F\((\w+), (\w+), (\w+), ([\w.]+), (\d+), (\d+), (\w+), (\w+), "(.*)"\)$'
    for record, name, kind, source, offset, arg, why, mark, meaning in re.findall(line, read("lua/src/read_fields.h"), re.M):
        a = int(arg)
        kind = KINDS[kind].format(a=a, b=a + 1, c=a + 2)
        out.setdefault(record, []).append((name, kind, source, offset, why, mark == "trial", meaning))
    return out


def page_fields():
    out = ""
    for record, listed in read_fields().items():
        out += f"\n### Read.{record}\n\n| Field | What it is |\n| --- | --- |\n"
        out += "".join(f"| `{name}`{' (trial)' * trial} | {meaning} |\n" for name, _, _, _, _, trial, meaning in listed)
    return out + "\n"


def spec_fields():
    out = ""
    for record, listed in read_fields().items():
        out += f"\n**`Read.{record}`**\n\n| Field | Value | From | Class | Meaning |\n| --- | --- | --- | --- | --- |\n"
        for name, kind, source, offset, why, trial, meaning in listed:
            out += f"| `{name}` | {kind} | `{source}`, {offset} | {why}{', trial' * trial} | {meaning} |\n"
    return out + "\n"


def rows(page, heading):
    part = page[page.index(f"\n## {heading}\n") + 1 :]
    part = part[: part.find("\n## ") if "\n## " in part else None]
    return [[c.strip() for c in line.strip("|").split(" | ")] for line in part.split("\n") if line.startswith("| `")]


def named(cell):
    """The functions a row is about: `Unit.type(unit)` is Unit.type, and `UnitDefs[type].custom` is UnitDefs[]."""
    return [re.sub(r"\[.*", "[]", re.sub(r"\(.*", "", n)) for n in re.findall(r"`([^`]+)`", cell)]


def problems(page):
    out = []

    def same(what, code, listed):
        for n in sorted(set(code) - set(listed)):
            out.append(f"{what}: {n} is in the code and not in the page")
        for n in sorted(set(listed) - set(code)):
            out.append(f"{what}: {n} is in the page and not in the code")

    same("match functions", match_functions(), [n for r in rows(page, "Match scripts: functions") for n in named(r[0])])
    client = rows(page, "Client scripts: functions")
    same("client functions", client_functions(), [n for r in client for n in named(r[0])])
    same("callbacks", callbacks(), [n for r in rows(page, "Client scripts: callbacks") for n in named(r[0])])
    for name, code in fields().items():
        text = next((r[1] for r in client if name in named(r[0])), "")
        listed = re.split(r"(?:Columns|Fields): ", text)
        same(name, code, re.findall(r"`(\w+)`", listed[1]) if len(listed) > 1 else [])
    same("shaders", shader_names(), [n for r in rows(page, "Shaders") for n in named(r[0])])
    listed = {named(r[0])[0]: r for r in rows(page, "Match scripts: hooks")}
    same("hooks", hooks(), listed)
    for name, (kind, fixed, item, subject) in hooks().items():
        if name not in listed:
            continue
        _, shown_kind, given = listed[name][:3]
        given, last = given.split(", "), (item > 0) + (kind != "Event")
        if shown_kind != kind + ", for a list" * (item > 0):
            out.append(f"hooks: {name} is of the kind {kind}")
        if len(given) != fixed + last:
            out.append(f"hooks: {name}'s function gets {fixed + last} arguments")
        if [i for i, g in enumerate(given) if g.startswith("**")] != [subject]:
            out.append(f"hooks: {name} is filtered by argument {subject + 1}")
    return out


def main(args):
    if args not in ([], ["--check"]):
        sys.exit(__doc__)
    wrong = [f"{PAGE}: {w}" for w in problems(read(PAGE))]
    of_changes = changes()
    for path, what, made in [(PAGE, "changes", of_changes), (LUA_SPEC, "changes", of_changes), (PAGE, "fields", page_fields()), (READ_SPEC, "fields", spec_fields())]:
        text = read(path)
        begin = f"<!-- {what}: a made table -->\n"
        start, end = text.index(begin) + len(begin), text.index(f"<!-- end of {what} -->")
        if text[start:end] == made:
            continue
        if args:
            wrong.append(f"{path}: the list of {what} is not the code's: run python3 -I tools/modding_reference.py")
        else:
            (ROOT / path).write_text(text[:start] + made + text[end:], encoding="utf-8", newline="\n")
    if wrong:
        sys.exit("\n".join(wrong))


if __name__ == "__main__":
    main(sys.argv[1:])
