"""Compare paired graph/context runs on trusted pinned checkouts using tiktoken 0.14.

Prints the new measurements, then fails if anything except a timing differs from
docs/persistent-results.json."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import tiktoken

kernel, atlas, graphify, wow = [Path(x).resolve(strict=True) for x in sys.argv[1:]]
recorded = json.loads((Path(__file__).resolve().parents[1]/'docs/persistent-results.json').read_bytes())
encoding = tiktoken.get_encoding("o200k_base")


def encode(data):
    return json.dumps(data, separators=(',', ':'), ensure_ascii=False, sort_keys=True)


def tokens(data):
    return len(encoding.encode_ordinary(encode(data)))


def clean(root):
    assert not subprocess.check_output(['git', '-C', root, 'status', '--porcelain']), f'{root} has local changes'


def stable(row):
    return {k: v for k, v in row.items() if not k.endswith('_ms')}


def compare(project, root, file, symbol):
    clean(root)

    def run(cmd, *extra, project=root):
        now = time.monotonic()
        data = subprocess.check_output([kernel, cmd, project, *([] if cmd == 'affected' else [cache]),
                                        file, symbol, '3', *extra], timeout=90)
        return json.loads(data), round((time.monotonic() - now) * 1000)

    with tempfile.TemporaryDirectory() as cache:
        reference, uncached_ms = run('affected')
        cold, cold_ms = run('graph')
        warm, warm_ms = run('graph')
        assert reference == cold['graph'] == warm['graph']
        assert not cold['cache']['reused'] and warm['cache']['reused']
        focus, focus_ms = run('focus', '1536')
        assert focus['policy']['semantic']['tree'] == reference['tree']
        packets = focus['policy']['semantic']['packets']
        assert len(packets) == 7
        sizes = {}
        for role, brief in packets.items():
            assert brief['target']['name'] == symbol and brief['syntax_only']
            assert len(encode({'semantic_context': brief}).encode()) - 1 <= 1536
            assert len(brief['callers']) + brief['omitted'] + 1 == len(reference['nodes'])
            assert brief['depth_limited'] == reference['depth_limited']
            sizes[role] = tokens({'semantic_context': brief})
        with tempfile.TemporaryDirectory() as temp:
            copy = Path(temp) / "project"
            shutil.copytree(root, copy, symlinks=True, ignore=shutil.ignore_patterns(".git"))
            with (copy / file).open("a") as out:
                out.write(f"\n\ndef atlas_persistence_probe():\n    return {symbol}()\n")
            changed, update_ms = run("graph", project=copy)
            fresh, _ = run("affected", project=copy)
            assert changed["cache"]["parsed"] == 1 and changed["cache"]["reused"] > 0
            assert changed["graph"] == fresh and fresh["tree"] != reference["tree"]
            assert any(n["symbol"]["name"] == "atlas_persistence_probe" and n["distance"] == 1
                       for n in fresh["nodes"].values())
            restored, _ = run("graph")
            assert restored["graph"] == reference
        full = tokens({'semantic_context': reference})
        return dict(project=project, revision=subprocess.check_output(
            ['git', '-C', root, 'rev-parse', 'HEAD'], text=True).strip(), file=file, symbol=symbol,
            cold=cold['cache'], warm=warm['cache'], changed=changed['cache'],
            update_ms=update_ms, edited_and_restored_equal=True, provider_usage="unmeasured", graph_equal=True, nodes=len(reference['nodes']),
            edges=len(reference['edges']), uncached_ms=uncached_ms, cold_ms=cold_ms,
            warm_ms=warm_ms, focus_ms=focus_ms, tokenizer='o200k_base', full_once=full,
            hypothetical_full_seven=7 * full, selected_seven=sum(sizes.values()), role_tokens=sizes,
            selected_callers={r: len(b['callers']) for r, b in packets.items()})


results = [compare('atlas-orchestrator', atlas, 'scripts/runcheck.py', 'green'),
           compare('graphify', graphify, 'graphify/affected.py', 'affected_nodes'),
           compare('WOW', wow, 'src/wow/twin/code_verifier.py', '_require_int')]
print(json.dumps(results, indent=2))
for root in (atlas, graphify, wow):
    clean(root)
assert len(results) == len(recorded), 'recorded projects differ'
changed = [f"{old['project']}.{key}: recorded {old.get(key)!r}, measured {new.get(key)!r}"
           for old, new in zip(map(stable, recorded), map(stable, results))
           for key in sorted(old.keys() | new.keys()) if old.get(key) != new.get(key)]
if changed:
    sys.exit('Graph measurements differ from the record:\n' + '\n'.join(changed))
