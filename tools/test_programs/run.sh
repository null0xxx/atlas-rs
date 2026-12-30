#!/bin/sh
# PROTOTYPE for ticket M1-53. Repeats every measurement of docs/test-programs.md in about a minute and a half. Exit code 0 and "RESULT holds" eight times are expected.
# usage: NODE_DEPS=<folder> PYTHON=<python> tools/test_programs/run.sh <folder for the reports> [folder with clones of semver and itertools]
# NODE_DEPS: npm i vitest@5.1.2 jest@30.5.2      PYTHON: a virtual environment with pytest==9.2.0 pytest-rerunfailures==16.7 pytest-xdist==3.9.0 pytest-asyncio==1.5.0 pytest-randomly==5.1.0 flaky==3.8.1 numpy==2.6.0
[ -n "$1" ] || { echo "name a folder for the reports"; exit 2; }
mkdir -p "$1"; out=$(realpath "$1"); real=${2:+$(realpath "$2")}; cd "$(dirname "$0")" || exit 2
export NODE_DEPS PYTHON PYTHONDONTWRITEBYTECODE=1; : "${PYTHON:=python3}"
python3 programs.py pytest unittest node > "$out/python-node.md" & python3 programs.py vitest jest > "$out/vitest-jest.md" & python3 programs.py cargo > "$out/cargo.md" & wait
"$PYTHON" compare_python.py > "$out/compare-python.md" & python3 compare_js.py > "$out/compare-js.md" & python3 compare_rust.py > "$out/compare-rust.md" & wait
python3 recognize.py > "$out/recognize.md" & python3 private_rust.py $real > "$out/private-rust.md" & wait
grep -H '^RESULT' "$out"/*.md; [ "$(cat "$out"/*.md | grep -c '^RESULT holds')" = 8 ]
