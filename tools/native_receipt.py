"""Check host tool events against a second direct kernel probe. No model invocation."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys


def extract(host, events):
    for event in events:
        kind = event.get("type")
        if host == "claude" and kind == "user":
            for block in event["message"]["content"]:
                if isinstance(block, dict) and block.get("type") == "tool_result":
                    for part in block["content"]:
                        if isinstance(part, dict) and 'atlas.native.v1' in part.get('text', ''):
                            yield json.loads(part['text'])
        if host == "codex" and kind == "item.completed":
            item = event["item"]
            if (item["type"] == "mcp_tool_call" and item["server"] == "atlas"
                    and item["tool"] == "atlas_verify" and item.get("result")):
                yield json.loads(item["result"]["content"][0]["text"])
        if host == "opencode" and kind == "tool_use":
            part = event["part"]
            if part["tool"] == "atlas_atlas_verify" and part["state"]["status"] == "completed":
                yield json.loads(part["state"]["output"])
        if host == "agy" and event.get("event") == "step_update":
            step = event["step_update"]
            if step.get("tool_name") == "run_command" and step["state"] == "DONE":
                output = step["tool_info"].get("output", "")
                if output.startswith("Command exited with code 0."):
                    for line in output.splitlines():
                        if line.startswith("{") and 'atlas.native.v1' in line:
                            yield json.loads(line)


def verify(kernel, host, project, pattern, trace):
    if trace.stat().st_size > 16 * 1024 * 1024:
        raise ValueError("trace too large")
    with trace.open() as f:
        receipt, = extract(host, map(json.loads, f))
    if (receipt["kernel"] != hashlib.sha256(kernel.read_bytes()).hexdigest()
            or receipt["host"] != host or receipt["pattern"] != pattern
            or receipt["verdict"] != "TestSignal"):
        raise ValueError("host receipt mismatch")
    direct = json.loads(subprocess.check_output(
        [kernel, "native", "verify", host, project, pattern], timeout=110))
    unit = direct["unit"]
    if unit == receipt["unit"] or direct != dict(receipt, unit=unit):
        raise ValueError("independent probe mismatch")
    return {"host_tool": receipt, "second_probe_unit": unit}


if __name__ == "__main__":
    binary, name, root, suite, log = sys.argv[1:]
    print(json.dumps(verify(Path(binary).resolve(), name, root, suite, Path(log))))
