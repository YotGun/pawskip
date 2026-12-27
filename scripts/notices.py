#!/usr/bin/env python3
"""Writes assets/Notices.txt from the licenses of everything built in."""
import json, pathlib, subprocess

root = pathlib.Path(__file__).resolve().parent.parent
meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=root))
tree = subprocess.check_output(["cargo", "tree", "-e", "normal", "--target", "all", "--prefix", "none", "-f", "{p}"], cwd=root, text=True)
used = {tuple(line.split()[:2]) for line in tree.splitlines() if line}
texts = {}
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if p["name"] == "pawskip" or (p["name"], "v" + p["version"]) not in used:
        continue
    folder = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.lower().startswith(("license", "copying", "unlicense")))
    # One of several licenses is enough, and MIT is the shortest.
    pick = next((f for f in files if "mit" in f.name.lower()), files[0] if files else None)
    if not pick:
        raise SystemExit(f"No license text for {p['name']}")
    text = pick.read_text(errors="replace").replace("\r", "").replace("\u00a9", "(c)").strip()
    texts.setdefault(text, []).append(f"{p['name']} {p['version']} ({p['license']})")
out = ["Pawskip contains these open source libraries. Their licenses follow.", ""]
for text, names in texts.items():
    out += ["=" * 72, *names, "=" * 72, "", text, ""]
out += ["=" * 72, "The Rust standard library (MIT OR Apache-2.0)", "=" * 72, "",
        "Copyright (c) The Rust Project Contributors", "https://github.com/rust-lang/rust", ""]
(root / "assets" / "Notices.txt").write_text("\n".join(out))
print("Wrote", len(texts), "licenses")
