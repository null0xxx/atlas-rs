"""Regenerate a test fixture from a trusted, clean checkout of the pinned Atlas."""
from pathlib import Path
import subprocess
import sys

root = Path(sys.argv[1]).resolve(strict=True)
def git(*args):
    return subprocess.check_output(["git", "-C", str(root), *args], text=True).strip()

if git("rev-parse", "HEAD") != "d66321e6041818658060c9a20f03aeaf040b6032" or git("status", "--porcelain"):
    raise SystemExit("Expected a clean Atlas d66321e checkout")
sys.path.insert(0, str(root))
from scripts.verdict import gate

def verdict(mask, severity):
    critic, ok, count, collected, lint, coverage, path, docs, schema = [
        bool(mask & 1 << i) for i in range(9)
    ]
    defect = [{"severity": severity}]
    return gate({"defects": defect if critic else []}, {
        "runcheck": {"ok": ok, "test_count": int(count), "new_tests_collected": collected},
        "lint_defects": defect if lint else [],
        "reqcoverage_defects": defect if coverage else [],
        "pathcheck_defects": defect if path else [],
        "docs_clean": docs, "schema_errors": ["error"] if schema else []
    })

for severity in ("CRITICAL","HIGH","MEDIUM","LOW"):
    for mask in range(512):
        print(severity, mask, verdict(mask, severity))
