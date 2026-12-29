#!/usr/bin/env python3
"""licences.py OUT: the licences of all the crates that go into the engine."""
import json, os, re, shutil, subprocess, sys
o = sys.argv[1]; here = os.path.dirname(os.path.abspath(__file__))
m = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-unknown-linux-gnu"], cwd=here, check=True, capture_output=True, text=True).stdout)
used = {n["id"] for n in m["resolve"]["nodes"]}
for p in m["packages"]:
    if p["id"] not in used or p["source"] is None: continue
    d = os.path.dirname(p["manifest_path"]); l = [f for f in sorted(os.listdir(d)) if re.match(r"(?i)(licen[sc]e|copying|notice|copyright)", f) and os.path.isfile(os.path.join(d, f))]
    t = os.path.join(o, f"{p['name']}-{p['version']}"); os.makedirs(t, exist_ok=True)
    for f in l: shutil.copyfile(os.path.join(d, f), os.path.join(t, f))
    if not l: open(os.path.join(t, "LICENCE"), "w").write(f"{p['name']} {p['version']}: {p['license']}\nby {', '.join(p['authors']) or 'its authors'}\n{p['repository'] or ''}\n")
