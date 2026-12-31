#!/bin/sh
# PROTOTYPE for ticket M1-53. Repeats every measurement of docs/test-programs.md in sequence. Exit code 0 and "RESULT holds" eight times are expected.
# usage: NODE_DEPS=<folder> PYTHON=<python> tools/test_programs/run.sh <folder for the reports> [folder with clones of semver and itertools]
# NODE_DEPS: npm i vitest@5.1.2 jest@30.5.2      PYTHON: a virtual environment with pytest==9.2.0 pytest-rerunfailures==16.7 pytest-xdist==3.9.0 pytest-asyncio==1.5.0 pytest-randomly==5.1.0 flaky==3.8.1 numpy==2.6.0
set -eu
[ -n "${1:-}" ] || { echo "name a folder for the reports"; exit 2; }
mkdir -p "$1"
out=$(realpath "$1")
real=${2:+$(realpath "$2")}
if [ -n "${NODE_DEPS:-}" ]; then NODE_DEPS=$(realpath "$NODE_DEPS"); fi
case "${PYTHON:-}" in
    /*) ;;
    */*) PYTHON="$PWD/$PYTHON" ;;
esac
cd "$(dirname "$0")"
export NODE_DEPS PYTHON PYTHONDONTWRITEBYTECODE=1
: "${PYTHON:=python3}"
report() {
    file="$out/$1.md"
    shift
    "$@" > "$file"
    [ "$(grep -c '^RESULT' "$file")" = 1 ]
    grep -H '^RESULT holds' "$file"
}
report python-node python3 programs.py pytest unittest node
report vitest-jest python3 programs.py vitest jest
report cargo python3 programs.py cargo
report compare-python "$PYTHON" compare_python.py
report compare-js python3 compare_js.py
report compare-rust python3 compare_rust.py
report recognize python3 recognize.py
report private-rust python3 private_rust.py ${real:+"$real"}
