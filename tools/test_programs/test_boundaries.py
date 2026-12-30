"""Counterexamples for selection, the JS comparison and its recognizer."""
from pathlib import Path
import os
import subprocess
import tempfile
import unittest
from programs import judge, UNCLEAR, PASSED, HERE


class Boundaries(unittest.TestCase):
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

    def test_only_the_requested_test_ran(self):
        def event(name):
            return dict(kind='test', id=name, name=name, state='passed', part='call')
        target = [event('test_new'), dict(kind='end')]
        self.assertEqual(judge(target, 'test_new', 0, False), PASSED)
        self.assertEqual(judge([event('test_other'), *target], 'test_new', 0, False), UNCLEAR)

    def test_named_array_subclass_is_not_a_plain_array(self):
        script = (HERE / 'same.js.txt').read_text() + """
const assert = require('node:assert/strict');
const other = new (class Array extends globalThis.Array { #hidden = 1 })();
assert.ok(same([], require('node:vm').runInNewContext('[]')));
for (const wrap of [x => x, x => [x], x => ({a:[x]})]) {
  assert.equal(same(wrap(other), wrap([])), false);
}
"""
        subprocess.run(['node', '-e', script], check=True)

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
