"""Counterexamples for selection, the JS comparison and its recognizer."""
from pathlib import Path
import os
import subprocess
import tempfile
import unittest
from programs import judge, UNCLEAR, PASSED, HERE


class Boundaries(unittest.TestCase):
    def test_node_named_test_with_legacy_isolation_option(self):
        # A forwarding wrapper reproduces the Node 22 option restriction only.
        # The real installed Node still has to execute the test and the listener.
        import shutil
        with tempfile.TemporaryDirectory() as tmp:
            wrapper = Path(tmp) / 'node'
            wrapper.write_text("""#!/bin/sh
echo "$1 $2" >> "$TRACE"
if [ "$MODE" = stable ]; then
    if [ "$2" = --version ]; then exit 0; fi
    exit 9
fi
if [ "$1" = --test-isolation=none ]; then exit 9; fi
if [ "$1" = --test ] && [ "$2" != --experimental-test-isolation=none ]; then exit 10; fi
exec "$REAL_NODE" "$@"
""")
            wrapper.chmod(0o700)
            trace = Path(tmp) / 'trace'
            env = dict(REAL_NODE=shutil.which('node'), PATH=str(tmp) + ':' + os.environ['PATH'],
                       TRACE=str(trace), MODE='stable')
            stable = '--test-isolation=none'
            legacy = '--experimental-test-isolation=none'
            from programs import run
            source = "import {test} from 'node:test'; test('test_new', () => {});"
            def attempt():
                return run('node', {'x.mjs': source}, 'x.mjs', 'test_new', env=env)[0]
            self.assertNotEqual(attempt(), PASSED)
            self.assertEqual(trace.read_text().splitlines(), [stable+' --version', '--test '+stable])
            trace.write_text('')
            env['MODE'] = 'legacy'
            self.assertEqual(attempt(), PASSED)
            self.assertEqual(trace.read_text().splitlines(),
                             [stable+' --version', legacy+' --version', '--test '+legacy])

    def test_json_events_preserve_unicode_separators_in_names(self):
        from programs import run
        name = 'one\u2028two\u2029three'
        source = "import {test} from 'node:test'; test('" + name + "', () => {});"
        self.assertEqual(run('node', {'x.mjs': source}, 'x.mjs', name)[0], PASSED)

    def test_stale_reports_cannot_mask_a_failed_command(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake = Path(tmp) / 'python3'
            fake.write_text('#!/bin/sh\nexit 1\n')
            fake.chmod(0o700)
            (Path(tmp) / 'old.md').write_text('RESULT holds\n' * 8)
            result = subprocess.run([HERE / 'run.sh', tmp], capture_output=True,
                                    env=dict(os.environ, PATH=tmp + ':' + os.environ['PATH'],
                                             PYTHON=str(fake)))
            self.assertNotEqual(result.returncode, 0)

    def test_broken_compiler_is_not_a_type_refusal(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake = Path(tmp) / 'rustc'
            fake.write_text('#!/bin/sh\necho "link failed" >&2\nexit 1\n')
            fake.chmod(0o700)
            result = subprocess.run([os.sys.executable, HERE / 'compare_rust.py'],
                                    capture_output=True, text=True,
                                    env=dict(os.environ, PATH=tmp + ':' + os.environ['PATH']))
            self.assertNotEqual(result.returncode, 0)
            self.assertIn('link failed', result.stderr)

    def test_missing_result_is_not_comparison_evidence(self):
        from programs import refusal_observed
        self.assertTrue(refusal_observed('failed', '', 1, False))
        for status in ('unclear', 'no result', 'pass and error'):
            self.assertFalse(refusal_observed(status, '', 1, False))
        self.assertFalse(refusal_observed('no result', 'cargo failed', 101, True))
        self.assertFalse(refusal_observed('no result', 'error[E0308]', 101, True))
        self.assertTrue(refusal_observed('no result', 'error[E0308]: mismatched types\n --> tests/new.rs:8:20\n8 | let got: i32 = f(1);', 101, True))

    def test_only_the_requested_test_ran(self):
        def event(name):
            return dict(kind='test', id=name, name=name, state='passed', part='call')
        target = [event('test_new'), dict(kind='end')]
        self.assertEqual(judge(target, 'test_new', 0, False), PASSED)
        for phase in ('setup', 'call', 'teardown'):
            other = dict(event('test_other'), state='skipped', part=phase, runner='pytest')
            self.assertEqual(judge([other, *target], 'test_new', 0, False), UNCLEAR)
        for state in ('passed', 'expected failure', 'unexpected pass'):
            other = dict(event('test_other'), state=state)
            self.assertEqual(judge([other, *target], 'test_new', 0, False), UNCLEAR)

    def test_named_array_subclass_is_not_a_plain_array(self):
        script = (HERE / 'same.js.txt').read_text() + """
const assert = require('node:assert/strict');
const C = class Object { #secret = 1 };
Object.setPrototypeOf(C.prototype, null);
assert.equal(same(new C(), {}), false);
const other = new (class Array extends globalThis.Array { #hidden = 1 })();
assert.ok(same([], require('node:vm').runInNewContext('[]')));
for (const wrap of [x => x, x => [x], x => ({a:[x]})]) {
  const proxy = new Proxy({a: 1}, {get: () => 2});
  assert.equal(same(wrap(proxy), wrap({a: 1})), false);
  assert.equal(same(wrap(other), wrap([])), false);
}
"""
        subprocess.run(['node', '-e', script], check=True)

    def test_rust_import_cannot_redefine_the_expected_type(self):
        with tempfile.TemporaryDirectory() as tmp:
            binary = Path(tmp) / 'strict'
            subprocess.run(['rustc', '--edition=2024', HERE / 'strict.rs', '-o', binary], check=True)
            text = subprocess.check_output([binary, 'write', 'cargo', 'test_new',
                                            'demo', 'i32', '1', '5', 'i32'])
            source = Path(tmp) / 'trial.rs'
            source.write_bytes(b'mod demo { pub type i32 = u8; pub fn i32(_: u8) -> u8 {5} }\n' + text)
            test = Path(tmp) / 'trial'
            subprocess.run(['rustc', '--edition=2024', '-Awarnings', '--test', source, '-o', test], check=True)
            subprocess.run([test], check=True)
            result = subprocess.check_output([binary, 'read'], input=text)
            self.assertFalse(result.startswith(b'strict:'))

    def test_js_import_cannot_shadow_an_expected_literal(self):
        with tempfile.TemporaryDirectory() as tmp:
            binary = Path(tmp) / 'strict'
            subprocess.run(['rustc', '--edition=2024', HERE / 'strict.rs', '-o', binary], check=True)
            for program in ('node', 'vitest', 'jest'):
                for name in ('undefined', 'NaN', 'Infinity'):
                    for function in ('f', name):
                        text = subprocess.check_output([binary, 'write', program, 'test_new',
                                                        './calc', function, '1', name])
                        result = subprocess.check_output([binary, 'read'], input=text)
                        self.assertEqual(result.startswith(b'strict:'), function == 'f', text)


if __name__ == '__main__':
    unittest.main()
