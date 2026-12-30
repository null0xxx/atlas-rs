# Persistent graph and role context

Atlas RS 0.18 adds two opt-in Linux commands. Both analyze Python definitions and reverse call candidates in a private snapshot. Existing discovery and approval commands retain their defaults.

## Run locally

Use a dedicated directory outside the project. This example uses a disposable cache. Reuse a private directory across sessions to keep the index.

```bash
KERNEL=./target/release/atlas-kernel
PROJECT=/path/to/atlas-orchestrator
CACHE=$(mktemp -d)
"$KERNEL" graph "$PROJECT" "$CACHE" scripts/runcheck.py green 3
"$KERNEL" focus "$PROJECT" "$CACHE" scripts/runcheck.py green 3 1536
```

The last number in the first command is the maximum depth, from 1 to 4. The second command adds a byte budget per role, up to 16,384 bytes. Use the returned `policy` object as the `context` field of a reviewed host task. Keep the policy file outside the project so it does not change the snapshot. Check the target before dispatch. A snapshot digest detects stale input but cannot authenticate a policy from an untrusted sender. The host must supply the policy. The packet contains metadata only. Sending source still requires explicit span grants.

## What persists

The scanner reads each current file and computes its hash. A fact record depends on the path, content, schema, extraction code and Cargo lockfile. Unchanged records skip parsing. Each query rebuilds the export table and resolves calls against the current files. This handles a new module that makes a previously unique name ambiguous. The graph remains a syntactic approximation. See the [decision record](adr/0001-semantic-cache.md) and [analysis limits](semantic.md).

Use one directory per project, owned by the current user with mode 0700. Atlas reserves `atlas-facts-v1` and `.atlas-facts-v1.next`. A directory lock serializes writers. A new generation replaces the old file after synchronization. The next writer discards an interrupted staging file. A checksum failure triggers re-extraction. Checksums detect corruption. A process running as the same user can forge records. Keep the directory private and discard it after a change in trust. To bypass the cache use `affected`.

Each generation holds up to 32 MiB. Old and new files can coexist during a write. Overflow records contribute to the current graph and appear in the uncached count. File names and symbols can reveal sensitive information. Exclude caches and task policies from redistribution. The graph uses the existing snapshot and observation limits. Parsing still runs in the kernel process.

## Role selection

Each candidate carries one shortest-path call site, the callee location, distance, test flag and basis. A stable path, line and name order resolves ties.

| Role | Priority |
| --- | --- |
| Context Scout | Nearby callers, production first at equal distance |
| Planner | Production callers, outermost first |
| Elite Coder | Production callers, nearest first |
| Correctness Critic | Nearby callers, tests first at equal distance |
| Code Quality Critic | Same-file candidates |
| Security Critic | Production calls supported by import spelling |
| Integration Critic | Candidate tests, nearest first |

Memory checks all seven packets against the current snapshot and shared target. It preserves coverage limits, counts omitted candidates and removes lower-priority callers when space runs short. An insufficient mandatory budget stops dispatch. The default aggregate allowance is twelve times the selected per-call budget. Existing job and call limits still apply. No graph edge changes a permission, establishes a test verdict or waives a critic.

## Measurements

[Raw results](persistent-results.json) include revision IDs and per-role counts. A controlled edit added one caller on a disposable copy of each project. All three edited graphs and the restored graphs matched fresh builds. Only the modified file required parsing in each edited copy.

| Checkout | Files reused after edit | Cold ms | Warm ms | Edit ms | Full graph once | Seven selected packets |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Atlas v5 | 254 | 489 | 40 | 36 | 7,136 | 2,856 |
| Graphify | 938 | 1,394 | 97 | 100 | 8,118 | 2,960 |
| WOW | 198 | 1,270 | 60 | 100 | 1,266 | 3,290 |

Times are individual observations. The final columns count serialized context tokens with o200k_base at 1,536 bytes per role. Across three queries the packets used 9,106 tokens. Repeating the complete graph seven times per query would use 115,640 tokens. That is a hypothetical comparison. With WOW, one complete graph was smaller than all seven packets combined. The previous default sent no graph. These tests establish neither lower provider charges nor better task outcomes.

To reproduce, install tiktoken 0.14.0 in a separate environment. The tokenizer may download its vocabulary on first use. Supply the three pinned checkouts in order. The script fails if a checkout has local changes or if anything except a timing differs from the recorded results. The full audit runs it when given the last two checkouts.

```bash
python3 -I tools/check_persistent.py "$KERNEL" "$ATLAS_V5" "$GRAPHIFY" "$WOW"
```

A useful next experiment would compare identical end-to-end tasks with and without the policy and record reviewer findings, retries, total tokens and accepted changes.
