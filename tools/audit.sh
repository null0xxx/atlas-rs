#!/usr/bin/env bash
# From the crate root. Requires Linux test isolation and the two pinned checkouts.
set -euo pipefail
atlas=$(realpath "${1:?Atlas checkout}")
hub=$(realpath "${2:?AIWorkHub checkout}")
out=${3:?new report directory}
mkdir -m 700 "$out"
out=$(realpath "$out")
bin=$(realpath "${CARGO_TARGET_DIR:-target}")/debug
trial="$bin/examples/agent_trial"
kernel="$bin/atlas-kernel"
python=${PYTHON:-python3}
cargo fmt --check
"$python" -IB tools/test_live.py
cargo test --locked --offline -q
cargo clippy --locked --offline --all-targets -- -D warnings
cargo build --locked --offline --bins --examples
"$python" -IB tools/inventory.py "$atlas" >"$out/inventory.tsv"
cmp fixtures/atlas-v5.tsv "$out/inventory.tsv"
"$python" -IB tools/legacy_oracle.py "$atlas" >"$out/legacy.txt"
cmp fixtures/legacy.txt "$out/legacy.txt"
audit_case(){
    local name=$1
    shift
    echo "Checking $name"
    "$python" -IB "tools/check_$name.py" "$@" >"$out/$name.json"
    echo "Passed $name"
}
audit_case evidence "$atlas" "$kernel"
audit_case execution "$kernel" "$atlas" "$hub"
audit_case agents "$trial" "$atlas"
audit_case context "$trial" "$kernel" "$atlas"
audit_case skills "$bin/examples" "$atlas"
for name in router weave weave_crash recovery remediation replanning hardening; do
    audit_case "$name" "$trial" "$atlas"
done
for name in router weave recovery remediation replanning; do
    cmp "docs/$name-results.json" "$out/$name.json"
done
test -z "$(git -C "$atlas" status --porcelain)"
test -z "$(git -C "$hub" status --porcelain)"
cargo build --release --locked --offline --bin atlas-kernel
audit_case governor "$bin/../release/atlas-kernel" "$atlas"
audit_case hosts "$bin/../release/atlas-kernel" "$atlas"
audit_case schedule "$bin/../release/atlas-kernel" "$atlas"
audit_case native "$bin/../release/atlas-kernel" "$atlas"
audit_case intent "$bin/../release/atlas-kernel" "$atlas"
audit_case release "$bin/../release/atlas-kernel" "$atlas"
audit_case counts "$bin/../release/atlas-kernel"
audit_case paired "$bin/../release/atlas-kernel" "$atlas"
echo "All checks passed"
