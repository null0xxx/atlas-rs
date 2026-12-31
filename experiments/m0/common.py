"""Shared, sequential milestone 0 experiments. Persist only portable evidence."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
from contextlib import contextmanager

RESULTS = Path(__file__).resolve().parents[2] / 'docs/m0-results.json'


def load():
    return json.loads(RESULTS.read_text()) if RESULTS.exists() else {}


def verdict(question: str, answer: str, evidence: dict, limits: list[str]) -> None:
    if answer not in ('yes', 'no', 'partly') or (answer == 'partly' and not limits):
        raise ValueError('missing verdict or limit')
    results = load()
    results[question] = dict(answer=answer, evidence=evidence, limits=limits)
    data = json.dumps(results, sort_keys=True, indent=2, allow_nan=False) + '\n'
    if any(home in data for home in (str(Path.home()), '/home/', '/Users/', '/root/')):
        raise ValueError('private path')
    with tempfile.NamedTemporaryFile('w', dir=RESULTS.parent, delete=False) as f:
        path = Path(f.name)
        try:
            f.write(data)
            f.flush()
            os.fsync(f.fileno())
            os.replace(path, RESULTS)
        finally:
            path.unlink(missing_ok=True)


def run(cmd: list, **kw) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, **({'text': True, 'capture_output': True,
                                  'timeout': 120, 'check': False} | kw))


@contextmanager
def scratch():
    with tempfile.TemporaryDirectory() as name:
        yield Path(name)
