"""Give a reviewed task a fresh run identity. Does not invoke any host."""
import argparse
import json
import secrets
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("template", type=Path)
parser.add_argument("destination", type=Path)
args = parser.parse_args()
task = json.loads(args.template.read_bytes())
if len(task["job"]["run"]) != 32:
    parser.error("expected a 32-byte run ID")
task["job"]["run"] = list(secrets.token_bytes(32))
with args.destination.open("x") as output:
    json.dump(task, output, indent=2)
    output.write("\n")
