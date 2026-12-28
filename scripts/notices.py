#!/usr/bin/env python3
"""Writes assets/Notices.txt from the licenses of everything built in."""
import json, pathlib, subprocess

root = pathlib.Path(__file__).resolve().parent.parent
meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked"], cwd=root))
targets = ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc",
           "x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"]
used = set()
for target in targets:
    tree = subprocess.check_output(["cargo", "tree", "-e", "normal", "--target", target, "--prefix", "none", "-f", "{p}"], cwd=root, text=True)
    used |= {tuple(line.split()[:2]) for line in tree.splitlines() if line}
texts = {}
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if p["name"] == "pawskip" or (p["name"], "v" + p["version"]) not in used:
        continue
    folder = pathlib.Path(p["manifest_path"]).parent
    files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.lower().startswith(("license", "copying", "unlicense")))
    if not files:
        # Some keep it only in their repository.
        files = [f for f in (root / "scripts" / "licenses").iterdir() if p["name"].startswith(f.stem)]
    if not files:
        raise SystemExit(f"No license text for {p['name']}")
    if " AND " not in (p["license"] or ""):
        # One of several licenses is enough, and MIT is the shortest.
        files = [next((f for f in files if "mit" in f.name.lower()), files[0])]
    text = "\n\n".join(f.read_text(errors="replace").replace("\r", "").replace("\u00a9", "(c)").strip() for f in files)
    texts.setdefault(text, []).append(f"{p['name']} {p['version']} ({p['license']})")
out = ["Pawskip contains these open source libraries. Their licenses follow.", ""]
for text, names in texts.items():
    out += ["=" * 72, *names, "=" * 72, "", text, ""]
out += ["=" * 72, "The Rust standard library (MIT OR Apache-2.0)", "=" * 72, "",
        "Copyright (c) The Rust Project Contributors", "https://github.com/rust-lang/rust", ""]
(root / "assets" / "Notices.txt").write_text("\n".join(out))
print("Wrote", len(texts), "licenses")
