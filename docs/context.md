# Atlas RS 0.5 · When is adding context worth it

**Decision.** The controller's internal numeric hashes should be removed from the text sent to the model. The Author's code and the changes that a critic must check must remain unchanged. We should include additional sources only when the controller can name a role and a question whose answer should be found there.

[Memory](../src/context.rs) · [Controller](../src/agents/mod.rs) · [Experiment code](../tools/check_context.py) · [Measurements](context-results.json) · [Live card](context-live.json)

## Review with Claude

In the first review, Claude pointed to invisible omission. A critic cannot challenge the loss of a condition it does not know about. The old and new code are therefore mandatory for critics. A model-written summary has no authority to replace the original code. In the second review, Claude asked for hash removal and additional sources to be measured separately. Both experiments were carried out.

A weakness remains. The controller may miss an important source from the outset. The selection log describes only the catalog that the controller permitted. We do not yet have a channel through which the model can request additional context. An unknown response format stops the run. The assumption that the model will always recognize insufficient context on its own has not been confirmed experimentally.

## Why this architecture

- [Atlas ContextGraph](https://github.com/null0xxx/atlas-orchestrator/blob/d66321e6041818658060c9a20f03aeaf040b6032/scripts/contextgraph.py) builds a representation at read time and limits its full serialized size. We keep this principle. A match of format and run number cannot by itself verify the contents of a new source. Here, the bytes of each permitted span are verified too.
- [AIWorkHub worker_context_budget](https://github.com/shrec/AIWorkHub/blob/f71bb61052a8255624a424b92ddcc78264755588/src/aiworkhub/worker_context_budget.py) accounts for mandatory rules separately and uses references to previously delivered context on retries. A new Atlas session is not guaranteed to have the previous session's memory. We therefore send the required text every time and count it in the total size.
- [AIWorkHub context_economics](https://github.com/shrec/AIWorkHub/blob/f71bb61052a8255624a424b92ddcc78264755588/src/aiworkhub/context_economics.py) measures different cases separately. Similarly, a comparison on identical text and a usage report from the real CLI mean different things.

## Context lifecycle

1. A trusted controller grants permission only for a specific UTF-8 span of a `scripts/*.py` file. A `Span` contains a byte range [start, end), a SHA-256 and roles. A `Policy` defines the search words for each role and the additional budget. Checking the contents for secrets is the controller's responsibility.
2. The Runtime creates a working copy and binds the sources to the run number, the initial tree and the rules. It adds new regressions after the store has been populated. The additional text is kept in an unnamed temporary file. This store is not reused once the process ends. Separately saved trial cards and responses are not subject to this policy.
3. The search score counts distinct shared words. Ties are ordered by file and byte range. Model-generated code cannot choose the search words. Synonyms and questions asked in another language may fail to find a match. Identical text is sent once. If both locations matter, the controller must state this in the mandatory context.
4. The additional text must fit in full after JSON escaping. The card shows the score and decision for each permitted span. The names of forbidden spans are not passed to the model. If the mandatory part exceeds the limit, the call is stopped. The overall limit applies to the whole task. An exact reserve for subsequent responses, which are unknown in advance, is not yet calculated.
5. The cache stores recently used texts and evicts the least recently used entry first. The upper limits are 128 spans, 8 KiB each, 1 MiB in total in the temporary store and at most 256 KiB in the cache. The cache size counts text bytes. The set of search words, serialization buffers, the index and the Claude process require additional RAM. A full reread of a large catalog may become expensive.

## Measurement on the same eight calls

The [responses from the first experiment](../fixtures/agents/transcript) are used unchanged. The original request hash, role, response hash and session were verified. The script separately checks that only the `preimage` arrays disappeared in the compact format. The original code hash is still verified by the controller. This experiment makes no additional model calls.

| User text | Bytes | o200k_base |
|---|---:|---:|
| Eight v0.4 requests | 35,994 | 9,651 |
| The same requests in compact form | 34,998 | 9,115 |
| Compact with selected excerpts | 38,105 | 9,962 |
| Compact with all five excerpts for both permitted critics | 46,760 | 12,369 |

The compact format saves 536 tokens, or 5.55%. Selection saves 19.46% compared with sending all five excerpts, and it **increases cost by 9.29%** compared with the compact format alone. Selection is therefore an additional capability that is disabled by default. `o200k_base` is a different tokenizer. These numbers cannot establish the savings for Claude.

From five hand-picked public excerpts, `runsignal.count` was selected for the Correctness Critic, and the part of `runcheck.run` that builds the result was selected for the Integration Critic. The search phrases are tailored to these examples. The selected and full additional contexts were built only to measure text. Their effect on model responses has not been measured. Peak text in the cache was 5,424 bytes. The 13 hits and 5 misses include repeated access to the same span for scoring and sending. They do not mean 13 API requests were saved.

In a stress test with 128 different 8 KiB spans, peak cache text was 16 KiB. A separate test confirmed identical results with the cache disabled, under forced eviction and with the catalog reordered. A stale hash, a damaged store, another run's identity, a role prohibition and the exact JSON limit were checked.

## Independent live run and follow-up verification

The same two changes were carried out with compact text in eight new Claude sessions. The sessions did not receive the five additional excerpts. 33,870 bytes were actually sent. The generated code differs from the previous experiment, so the difference between these two runs cannot be attributed to the format alone. The [data saved from the CLI responses](../fixtures/agents/compact) totals `input_tokens=16`, `cache_creation_input_tokens=38494`, `cache_read_input_tokens=5192` and `output_tokens=10111`. Taking the first number alone would omit the cache cost. The corresponding CLI report for the previous experiment was not saved.

Initially, 85 tests passed. Both new groups failed on the initial code. On the candidate, 97 tests passed and all four critics returned empty findings. At that point the status was Ready. Later, a [separate test](../fixtures/agents/fixture_skip.py) showed that both candidates lose one real success when a class is skipped. A single skipped method produces the same summary. The exact answer cannot always be determined from this text.

**The recommendation is that both candidates remain unapproved.** The new regression is mandatory for future live runs of the example. When the recorded compact responses are replayed, the current check ends with Blocked status after the fourth call. The historical Ready card remains unchanged. Solving the problem requires per-test events or an explicit uncertainty status.

## Reproduction

You need a [Linux environment](execution.md), a clean [Atlas d66321e](https://github.com/null0xxx/atlas-orchestrator/tree/d66321e6041818658060c9a20f03aeaf040b6032) and, for the measurement script only, Python's `tiktoken==0.14.0` with its `o200k_base` vocabulary. The first load may require internet access. The new Rust module added no new dependencies.

```sh
cargo test --locked
cargo build --locked --bins --examples
BIN="${CARGO_TARGET_DIR:-target}/debug"
python3 -I tools/check_context.py "$BIN/examples/agent_trial" "$BIN/atlas-kernel" "$ATLAS"
"$BIN/examples/agent_trial" --challenge "$ATLAS" fixtures/agents/compact
```

These commands do not call Claude. `--measure` also prints the full text. Use its output only on public trial data. The mode for a new paid experiment is `--live-claude`, and it requires a new response directory.

The next decision requires tasks from different projects, including cases where the needed connection cannot be found through shared words. With the same budget, we should compare missed defects, unnecessary blocks, total tokens and duration. Based on this single experiment, we cannot conclude that quality is preserved.
