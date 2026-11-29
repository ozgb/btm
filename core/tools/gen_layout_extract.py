"""Writes src/layout_extract.json from the kit's layout.json: each record's size and its fields (base fields flattened
at their offsets), and the class word table. The host group reads it to make the objects of a recording.

    python3 -I tools/gen_layout_extract.py /data/layout.json src/layout_extract.json
"""
import json, sys

src, dst = sys.argv[1:3]
l = json.load(open(src))
r = l["records"]


def fields(t, base=0, seen=()):
    out = {}
    rec = r.get(t)
    if rec is None or t in seen:
        return out
    for b in rec.get("bases", []):
        out.update(fields(b["type"], base + b["offset"], seen + (t,)))
    for f in rec["fields"]:
        if "bit_offset" in f:
            continue
        out[f["name"]] = [base + f["offset"], f.get("size"), f["type"]]
    return out


out = {
    "records": {k: {"size": v["size"], "fields": fields(k)} for k, v in r.items()},
    "class_words": l["class_words"],
}
json.dump(out, open(dst, "w"), separators=(",", ":"), sort_keys=True)
