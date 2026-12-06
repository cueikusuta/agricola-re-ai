"""Temporary: surface cargo-nextest failures as GitHub check-run annotations."""
import re
import subprocess
import sys

text = open(sys.argv[1], encoding="utf-8", errors="replace").read()
text = re.sub(r"\x1b\[[0-9;]*m", "", text)

failed = [line.strip() for line in text.splitlines() if "FAIL" in line and "[" in line]
for line in failed[:10]:
    subprocess.run(["echo", "::error title=failed test::" + line[:600]], check=False)

markers = ["Final test run failed", "FAILURES", "failures:"]
idx = -1
for marker in markers:
    idx = text.rfind(marker)
    if idx != -1:
        break
tail = text[max(idx, 0):]
for start in range(0, min(len(tail), 24000), 3000):
    chunk = tail[start:start + 3000].replace("\n", " | ")
    subprocess.run(["echo", "::error title=detail::" + chunk], check=False)
