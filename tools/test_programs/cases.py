"""Planted cases for programs.py: (program, case, what E5 must see, files, (file, name), options)"""
P, F, N, U, C = "passed", "failed", "no result", "unclear", "pass and error"
CASES = []
def add(prog, name, must, files, at, **k): CASES.append((prog, name, must, files, at, k))

# ---------------------------------------------------------------- pytest
H = "import pytest, os, unittest\n"
def py(name, must, text, at="test_new", files={}, **k): add("pytest", name, must, {"test_x.py": H + text, **files}, ("test_x.py", at), **k)
OK, NO = "def test_new(): assert 1 == 1\n", "def test_new(): assert 1 == 2\n"
py("passes", P, OK); py("fails", F, NO)
py("a neighbour whose name begins the same fails", P, OK + "def test_new_2(): assert 0\ndef test_ne(): assert 0\n")
py("test in a class", P, "class TestA:\n    def test_new(self): pass\nclass TestB:\n    def test_new(self): assert 0\n", "TestA::test_new")
py("own setup fails", F, "@pytest.fixture\ndef f(): assert 0\ndef test_new(f): pass\n")
py("own teardown fails", F, "@pytest.fixture\ndef f():\n    yield\n    assert 0\ndef test_new(f): pass\n")
py("shared setup fails", F, "@pytest.fixture(scope='module', autouse=True)\ndef f(): assert 0\ndef test_new(): pass\n")
py("shared teardown fails", F, "@pytest.fixture(scope='module', autouse=True)\ndef f():\n    yield\n    assert 0\ndef test_new(): pass\n")
py("hook at the end of the run fails", C, OK, files={"conftest.py": "def pytest_sessionfinish(): raise RuntimeError('x')\n"})
py("skipped", U, "@pytest.mark.skip\n" + OK); py("skips itself inside", U, "def test_new(): pytest.skip('x')\n")
py("whole file skipped, the test is not named", U, "pytest.importorskip('nope')\n" + OK)
py("expected failure", U, "@pytest.mark.xfail\n" + NO); py("unexpected pass", U, "@pytest.mark.xfail\n" + OK)
py("unexpected pass, strict", F, "@pytest.mark.xfail(strict=True)\n" + OK)
py("text cannot be read", N, "def test_new(: pass\n"); py("import fails", N, "from os import nope\n" + OK); py("name does not exist", N, "def test_other(): pass\n")
py("two parameter sets", U, "@pytest.mark.parametrize('v', [1, 2])\ndef test_new(v): pass\n")
py("two parameter sets, one fails", F, "@pytest.mark.parametrize('v', [1, 2])\ndef test_new(v): assert v == 1\n")
py("a part (subtest) fails", F, "def test_new(subtests):\n    with subtests.test('a'): assert 0\n")
py("a part (subtest) is skipped", U, "def test_new(subtests):\n    with subtests.test('a'): pytest.skip('x')\n")
py("parts (subtests) pass", P, "def test_new(subtests):\n    with subtests.test('a'): pass\n    with subtests.test('b'): pass\n")
ONCE = "n = 0\ndef once():\n    global n\n    n += 1\n    assert n > 1\n"
py("repeated by a mark until it passes, pytest-rerunfailures", F, ONCE + "@pytest.mark.flaky(reruns=2)\ndef test_new(): once()\n", more=["-p", "no:flaky"])
py("repeated by the project's settings, pytest-rerunfailures", F, ONCE + "def test_new(): once()\n", files={"pytest.ini": "[pytest]\naddopts = --reruns 2\n"}, more=["--reruns", "0", "-p", "no:flaky"])
py("repeated by the package flaky, which does not say that it failed", U, "from flaky import flaky\n" + ONCE + "@flaky(max_runs=3)\ndef test_new(): once()\n", more=["-p", "no:rerunfailures", "--no-flaky-report"])
py("process ends itself with status 0 inside the test", N, "def test_new(): os._exit(0)\n")
py("passes, then the process crashes at the end", C, "import atexit\natexit.register(os.abort)\n" + OK)
py("passes, then hangs", U, "import atexit, time\natexit.register(time.sleep, 99)\n" + OK, limit=8)
py("fails, then hangs", F, "import atexit, time\natexit.register(time.sleep, 99)\n" + NO, limit=8)
py("hangs inside the test", U, "def test_new():\n    while True: pass\n", limit=8)
py("runs in worker processes (pytest-xdist)", P, OK, more=["-n", "2"]); py("fails in a worker process (pytest-xdist)", F, NO, more=["-n", "2"])
py("setUpClass of a unittest class fails", F, "class A(unittest.TestCase):\n    @classmethod\n    def setUpClass(c): 1/0\n    def test_new(self): pass\n", "A::test_new")
py("test prints a line that looks like a result", F, "def test_new():\n    os.write(1, b'test_x.py::test_new PASSED\\n1 passed\\n'); assert 0\n")
py("error in a thread of its own", P, "import threading\ndef test_new():\n    t = threading.Thread(target=lambda: 1/0); t.start(); t.join()\n")
py("project's settings leave the test out", N, OK, files={"pytest.ini": "[pytest]\naddopts = -m slow\n"})
py("settings add another file, which has a test of the same name", U, "@pytest.mark.slow\n" + NO, files={"test_z.py": "def test_new(): pass\n", "pytest.ini": "[pytest]\naddopts = test_z.py -m \"not slow\"\nmarkers = slow\n"})
from_open = "from unittest.mock import mock_open, patch\ndef test_new(monkeypatch):\n    monkeypatch.setattr('builtins.open', mock_open(read_data='x'))\n    "
py("test replaces open(), passes", P, from_open + "assert open('a').read() == 'x'\n"); py("test replaces open(), fails", F, from_open + "assert open('a').read() == 'y'\n")
py("test clears the environment", P, "from unittest.mock import patch\n@pytest.fixture(autouse=True)\ndef e():\n    with patch.dict(os.environ, {}, clear=True): yield\n" + OK)
py("asynchronous test without a plugin for it", F, "async def test_new(): pass\n", more=["-p", "no:asyncio"])

SUB = "test/deep/"
SLOW = "[pytest]\naddopts = test_z.py -m \"not slow\"\nmarkers = slow\n"
py("another file imports the test and runs it in its place", U, "pytestmark = pytest.mark.slow\nV = 0\ndef test_new(): assert V == 1\n", files={"test_z.py": "import test_x\nfrom test_x import test_new\ntest_x.V = 1\n", "pytest.ini": SLOW})
py("the test comes from a class in another file", P, "from base import Base\nclass TestA(Base): pass\n", "TestA::test_new", files={"base.py": "class Base:\n    def test_new(self): pass\n"})
py("settings in a neighbouring folder add another file, which is broken", U, "@pytest.mark.slow\n" + OK, files={"test_z.py": "import nope\n", "config/pytest.ini": SLOW}, more=["-c", "config/pytest.ini"])
for n, m, t in (("passes", P, OK), ("fails", F, NO), ("import fails", N, "from os import nope\n" + OK)):
    add("pytest", "settings in a neighbouring folder: " + n, m, {"test_x.py": H + t, "config/pytest.ini": "[pytest]\n"}, ("test_x.py", "test_new"), more=["-c", "config/pytest.ini"])
for n, m, t in (("passes", P, OK), ("fails", F, NO), ("import fails", N, "from os import nope\n" + OK), ("process ends itself with status 0 inside the test", N, "def test_new(): os._exit(0)\n")):
    add("pytest", "in a subfolder that has its own settings: " + n, m, {SUB + "test_x.py": H + t, "test/pytest.ini": "[pytest]\n"}, (SUB + "test_x.py", "test_new"))

# ---------------------------------------------------------------- unittest
def ut(name, must, body, at="A.test_new", head="", more_files={}, **k): add("unittest", name, must, {**more_files, "test_x.py": "import unittest, os, atexit, time\n" + head + "class A(unittest.TestCase):\n    pass\n" + "".join("    " + l + "\n" for l in body.splitlines())}, ("test_x.py", at), **k)
OK, NO = "def test_new(self): self.assertEqual(1, 1)\n", "def test_new(self): self.assertEqual(1, 2)\n"
ut("passes", P, OK); ut("fails", F, NO); ut("a neighbour whose name begins the same fails", P, OK + "def test_new_2(self): 1/0\n")
ut("own setup fails", F, "def setUp(self): 1/0\n" + OK); ut("own teardown fails", F, "def tearDown(self): 1/0\n" + OK); ut("own cleanup fails", F, "def test_new(self): self.addCleanup(lambda: 1/0)\n")
ut("setUpClass fails", N, "@classmethod\ndef setUpClass(c): 1/0\n" + OK); ut("tearDownClass fails", C, "@classmethod\ndef tearDownClass(c): 1/0\n" + OK)
ut("setUpModule fails", N, OK, head="def setUpModule(): 1/0\n"); ut("setUpClass skips", U, "@classmethod\ndef setUpClass(c): raise unittest.SkipTest('x')\n" + OK)
ut("skipped", U, "@unittest.skip('x')\n" + OK); ut("whole file skipped", U, OK, head="raise unittest.SkipTest('x')\n")
ut("expected failure", U, "@unittest.expectedFailure\n" + NO); ut("unexpected success", U, "@unittest.expectedFailure\n" + OK)
ut("a part (subTest) fails", F, "def test_new(self):\n    with self.subTest('a'): 1/0\n"); ut("a part (subTest) is skipped", U, "def test_new(self):\n    with self.subTest('a'): self.skipTest('x')\n    self.assertTrue(1)\n")
ut("parts (subTest) pass", P, "def test_new(self):\n    with self.subTest('a'): pass\n    with self.subTest('b'): pass\n")
ut("the class comes from another file", U, "", at="B.test_new", head="from base import B\n", more_files={"base.py": "import unittest\nclass B(unittest.TestCase):\n    def test_new(self): pass\n"})
ut("text cannot be read", N, OK, head="x = = 1\n"); ut("import fails", N, OK, head="from os import nope\n"); ut("name does not exist", N, "def test_other(self): pass\n")
ut("test replaces open()", F, "def test_new(self):\n    unittest.mock.patch('builtins.open').start(); self.fail()\n", head="import unittest.mock\n"); ut("test clears the environment", P, "def test_new(self): os.environ.clear()\n")
ut("process ends itself with status 0 inside the test", N, "def test_new(self): os._exit(0)\n")
ut("passes, then the process crashes at the end", C, OK, head="atexit.register(os.abort)\n")
ut("passes, then hangs", U, OK, head="atexit.register(time.sleep, 99)\n", limit=8); ut("fails, then hangs", F, NO, head="atexit.register(time.sleep, 99)\n", limit=8)

# ---------------------------------------------------------------- Vitest and Jest, the same texts
def js(name, must, body, at="test_new", jest=None, files={}, only=None, vitest_files={}, jest_files={}, **k):
    if only != "jest": add("vitest", name, must, {"x.test.ts": "import { test, expect, describe, beforeAll, afterAll, beforeEach, afterEach, vi } from 'vitest';\n" + body, **files, **vitest_files}, ("x.test.ts", at), **k)
    if only != "vitest": add("jest", name, jest or must, {"package.json": "{}", "x.test.js": body, **files, **jest_files}, ("x.test.js", at), **k)
OK, NO, BOOM = "test('test_new', () => { expect(1).toBe(1); });\n", "test('test_new', () => { expect(1).toBe(2); });\n", "() => { throw new Error('x'); }"
js("passes", P, OK); js("fails", F, NO); js("a neighbour whose name contains it fails", P, OK + "test('test_new 2', " + BOOM + "); test('a test_new', " + BOOM + ");\n")
js("test in a group", P, "describe('g', () => { " + OK + "});\ndescribe('h', () => { " + NO + "});\n", "g >> test_new"); js("name with special characters", P, "test('a (b) [c] $1.*', () => {});\n", "a (b) [c] $1.*")
js("own setup fails", F, "beforeEach(" + BOOM + ");\n" + OK); js("own teardown fails", F, "afterEach(" + BOOM + ");\n" + OK)
js("shared setup fails", U, "beforeAll(" + BOOM + ");\n" + OK, jest=F); js("shared teardown fails", C, "afterAll(" + BOOM + ");\n" + OK)
js("shared teardown of a group fails", C, "describe('g', () => { afterAll(" + BOOM + ");\n" + OK + "});", "g >> test_new")
js("skipped", U, "test.skip('test_new', () => {});\n"); js("group skipped", U, "describe.skip('g', () => { " + OK + "});\n", "g >> test_new"); js("only announced (todo)", U, "test.todo('test_new');\n")
js("text expects a failure (test.fails)", P, "test.fails('test_new', " + BOOM + ");\n", only="vitest"); js("text expects a failure (test.failing)", P, "test.failing('test_new', " + BOOM + ");\n", only="jest")
js("text cannot be read", N, "const x = = 1;\n" + OK); js("import fails", N, "import { a } from './nope';\ntest('test_new', () => { a(); });\n", only="vitest"); js("import fails", N, "require('./nope');\n" + OK, only="jest"); js("name does not exist", N, "test('other', () => {});\n")
js("name used twice", U, OK + OK); js("two parameter sets with the same name", U, "test.each([1, 2])('test_new', () => {});\n")
ONCE = "let n = 0; const once = () => { if (!n++) throw new Error('x'); };\n"
js("repeated by its own text until it passes", F, ONCE + "test('test_new', { retry: 2 }, once);\n", only="vitest"); js("repeated by its own text until it passes", F, ONCE + "jest.retryTimes(2);\ntest('test_new', once);\n", only="jest")
js("repeated by the project's settings", F, ONCE + "test('test_new', once);\n", only="vitest", vitest_files={"vitest.config.ts": "export default { test: { retry: 2 } };\n"})
js("repeated by the project's settings", F, ONCE + "test('test_new', once);\n", only="jest", jest_files={"s.js": "jest.retryTimes(2);\n", "package.json": '{"jest":{"setupFilesAfterEnv":["<rootDir>/s.js"]}}'})
js("error after the test, while the program still runs", C, OK + "afterAll(() => new Promise(r => { setTimeout(" + BOOM + ", 10); setTimeout(r, 200); }));\n", only="vitest")
js("the same, the project's settings hide such errors", C, OK + "afterAll(() => new Promise(r => { setTimeout(" + BOOM + ", 10); setTimeout(r, 200); }));\n", only="vitest", vitest_files={"vitest.config.ts": "export default { test: { dangerouslyIgnoreUnhandledErrors: true } };\n"})
js("project runs every file in two set-ups", U, OK, only="vitest", vitest_files={"vitest.config.ts": "export default { test: { projects: [{ test: { name: 'a' } }, { test: { name: 'b' } }] } };\n"})
js("project runs every file in two set-ups", U, OK, only="jest", jest_files={"package.json": '{"jest":{"projects":[{"displayName":"a"},{"displayName":"b","testEnvironment":"node"}]}}'})
js("compares with a stored value that does not exist", F, "test('test_new', () => { expect(5).toMatchSnapshot(); });\n")
js("process ends itself with status 0 inside the test", F, "test('test_new', () => { process.exit(0); });\n", jest=N)
js("fails, the project's settings make the exit status 0", F, NO, only="jest", jest_files={"package.json": '{"jest":{"testFailureExitCode":0}}'})
js("another file whose path contains this one passes, this one is left out by the settings", U, NO, only="vitest", vitest_files={"vitest.config.ts": "export default { test: { include: ['src/**/*.test.ts'] } };\n", "src/x.test.ts": "import { test } from 'vitest';\n" + "test('test_new', () => {});\n"})
js("another file whose path contains this one cannot be loaded", U, OK, only="vitest", vitest_files={"src/x.test.ts": "import './nope';\n"})
js("another file whose path begins with this one ran too", U, OK, only="vitest", vitest_files={"x.test.tsx": "import { test } from 'vitest';\n" + OK.replace("expect(1).toBe(1);", "")})
js("the same, the project's settings filter errors", U, OK + "afterAll(() => new Promise(r => { setTimeout(" + BOOM + ", 10); setTimeout(r, 200); }));\n", only="vitest", vitest_files={"vitest.config.ts": "export default { test: { onUnhandledError() { return false; } } };\n"})
js("a neighbour is named like a part of it", P, OK + "test('test_new > b', () => {});\n")
js("run several times on purpose (repeats)", U, "test('test_new', { repeats: 2 }, () => {});\n", only="vitest")
js("hangs inside the test", U, "test('test_new', () => { while (true); });\n", limit=10)

# ---------------------------------------------------------------- node:test
def nd(name, must, body, at="test_new", **k): add("node", name, must, {"x.test.js": "const { test, describe, before, after, beforeEach, afterEach } = require('node:test'); const assert = require('assert');\n" + body}, ("x.test.js", at), **k)
OK, NO = "test('test_new', () => assert.equal(1, 1));\n", "test('test_new', () => assert.equal(1, 2));\n"
nd("passes", P, OK); nd("fails", F, NO); nd("a neighbour whose name contains it fails", P, OK + "test('test_new 2', " + BOOM + "); test('a test_new', " + BOOM + ");\n")
nd("test in a group", P, "describe('g', () => { " + OK + "});\ndescribe('h', () => { " + NO + "});\n", "g >> test_new")
nd("own setup fails", F, "beforeEach(" + BOOM + ");\n" + OK); nd("own teardown fails", F, "afterEach(" + BOOM + ");\n" + OK)
nd("shared setup of a group fails", F, "describe('g', () => { before(" + BOOM + ");\n" + OK + "});", "g >> test_new")
nd("shared teardown of a group fails, exit status 0", C, "describe('g', () => { after(" + BOOM + ");\n" + OK + "});", "g >> test_new"); nd("shared teardown of the file fails", C, "after(" + BOOM + ");\n" + OK)
nd("skipped", U, "test.skip('test_new', () => {});\n"); nd("only announced (todo), fails", U, "test.todo('test_new', " + BOOM + ");\n")
nd("a part (subtest) fails", F, "test('test_new', async t => { await t.test('a', " + BOOM + "); });\n"); nd("a part (subtest) is skipped", U, "test('test_new', async t => { await t.test('a', { skip: true }, () => {}); });\n")
nd("parts (subtests) pass", P, "test('test_new', async t => { await t.test('a', () => {}); await t.test('test_new', () => {}); });\n")
nd("a part of a test in a group is skipped", U, "describe('g', () => { test('test_new', async t => { await t.test('a', { skip: true }, () => {}); }); });\n", "g >> test_new")
nd("a part of a test in a group is announced (todo) and fails", U, "describe('g', () => { test('test_new', async t => { await t.test('a', { todo: true }, " + BOOM + "); }); });\n", "g >> test_new")
nd("a part of a test in a group fails", F, "describe('g', () => { test('test_new', async t => { await t.test('a', " + BOOM + "); }); });\n", "g >> test_new")
nd("a test inside a test is asked for, which Node cannot start alone", N, "test('g', async t => { await t.test('test_new', () => {}); });\n", "g >> test_new")
nd("whole group skipped, which Node does not say", N, "describe('g', { skip: true }, () => { " + OK + "});\n", "g >> test_new")
nd("text cannot be read", N, "const x = = 1;\n" + OK); nd("import fails", N, "require('./nope');\n" + OK); nd("name does not exist", N, "test('other', () => {});\n")
nd("name used twice", U, OK + OK); nd("error after the test", C, OK + "setTimeout(" + BOOM + ", 100);\n")
nd("a group has the name of the test", N, "describe('test_new', () => {});\n"); nd("process ends itself with status 0 inside the test", N, "test('test_new', () => process.exit(0));\n"); nd("process ends itself with status 0 after the test", N, OK + "after(() => process.exit(0));\n")
nd("passes, then hangs", U, OK + "setInterval(() => 0, 1000);\n", limit=8); nd("fails, then hangs", F, NO + "setInterval(() => 0, 1000);\n", limit=8)

for n, m, t in (("passes", P, OK), ("fails", F, NO), ("name does not exist", N, "test('other', () => {});\n"), ("process ends itself with status 0 inside the test", N, "test('test_new', () => process.exit(0));\n")):
    add("node", "in a subfolder: " + n, m, {SUB + "x.test.js": "const { test } = require('node:test'); const assert = require('assert');\n" + t}, (SUB + "x.test.js", "test_new"))
for n, m, t in (("passes", P, "expect(1).toBe(1);"), ("fails", F, "expect(1).toBe(2);")):
    add("vitest", "in a subfolder: " + n, m, {SUB + "x.test.ts": "import { test, expect } from 'vitest';\ntest('test_new', () => { " + t + " });\n"}, (SUB + "x.test.ts", "test_new"))
    add("jest", "in a subfolder: " + n, m, {"package.json": "{}", SUB + "x.test.js": "test('test_new', () => { " + t + " });\n"}, (SUB + "x.test.js", "test_new"))

# ---------------------------------------------------------------- cargo test (libtest)
def rs(name, must, text, at="test_new", files={}, **k): add("cargo", name, must, {"Cargo.toml": '[package]\nname="demo"\nversion="0.1.0"\nedition="2024"\n', "src/lib.rs": "pub fn one() -> i32 { 1 }\n/// ```\n/// panic!()\n/// ```\npub fn d() {}\n#[test] fn inner() { panic!() }\n", "tests/new.rs": text, **files}, ("tests/new.rs", at), **k)
OK, NO = "#[test] fn test_new() { assert_eq!(demo::one(), 1); }\n", "#[test] fn test_new() { assert_eq!(demo::one(), 2); }\n"
rs("passes, other targets fail", P, OK, files={"tests/other.rs": "#[test] fn test_new() { panic!() }\n"}); rs("fails", F, NO)
rs("a neighbour whose name contains it fails", P, OK + "#[test] fn test_new_2() { panic!() }\n#[test] fn a_test_new() { panic!() }\n"); rs("test in a module", P, "mod a { #[test] fn test_new() {} }\n" + NO, "a::test_new")
rs("ignored", U, "#[ignore] " + OK); rs("ignored with a reason", U, '#[ignore = "slow"] ' + OK); rs("not compiled (cfg)", N, "#[cfg(any())] " + OK)
rs("text expects a panic", P, "#[test] #[should_panic] fn test_new() { panic!() }\n"); rs("text expects a panic, none comes", F, "#[test] #[should_panic] fn test_new() {}\n")
rs("text cannot be read", N, "fn x( {}\n" + OK); rs("function missing", N, "#[test] fn test_new() { demo::nope(); }\n"); rs("name does not exist", N, "#[test] fn other() {}\n")
rs("process ends itself with status 0 inside the test", N, "#[test] fn test_new() { std::process::exit(0) }\n"); rs("process aborts inside the test", N, "#[test] fn test_new() { std::process::abort() }\n")
BYE = 'extern "C" fn bye() { std::process::abort() }\nunsafe extern "C" { fn atexit(f: extern "C" fn()) -> i32; }\n'
rs("passes, then the process crashes at the end", C, BYE + "#[test] fn test_new() { unsafe { atexit(bye); } }\n")
def child(t, end=""): return '#[test] fn test_new() { std::process::Command::new("printf").arg("' + t + '").status().unwrap(); ' + end + "}\n"
rs("a program started by the test writes a line, passes", P, child("hello\\\\n")); rs("a program started by the test writes a line, fails", F, child("hello\\\\n", "panic!()"))
rs("it writes no end of line and tears the result line, passes", U, child("hello")); rs("it writes no end of line and tears the result line, fails", U, child("hello", "panic!()"))
rs("it writes a line that looks like a pass, fails", F, child("test test_new ... ok\\\\n", "panic!()"))
rs("with one thread it writes between name and result, passes", U, child("hello\\\\n"), more=["--test-threads=1"]); rs("with one thread it writes ok, fails", U, child("ok\\\\n", "panic!()"), more=["--test-threads=1"])
rs("it writes a line that looks like a pass, then the process crashes", C, child("test test_new ... ok\\\\n", "std::process::abort()"))
rs("project switches the report to dots", P, OK, files={".cargo/config.toml": "[term]\nquiet = true\n"})
rs("error in a thread of its own", P, "#[test] fn test_new() { let _ = std::thread::spawn(|| panic!()).join(); }\n")
rs("hangs inside the test", U, "#[test] fn test_new() { loop { std::thread::sleep(std::time::Duration::from_secs(1)) } }\n", limit=20)
rs("target has its own test harness", N, 'fn main() { println!("all fine"); }\n', files={"Cargo.toml": '[package]\nname="demo"\nversion="0.1.0"\nedition="2024"\n[[test]]\nname="new"\nharness=false\n'})
