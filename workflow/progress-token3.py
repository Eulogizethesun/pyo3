#!/usr/bin/env python3
"""Round-3 progress token: hash of progress/report files + git HEAD."""
import hashlib
import pathlib
import subprocess

h = hashlib.sha256()
for name in (
    "PROGRESS3.md",
    "perf-report/RESULTS-ROUND3.md",
):
    p = pathlib.Path(name)
    if p.is_file():
        h.update(p.read_bytes())
try:
    head = subprocess.run(
        ["git", "rev-parse", "HEAD"], capture_output=True, text=True, timeout=30
    ).stdout.strip()
    h.update(head.encode())
except Exception:
    pass
print(h.hexdigest()[:16])
