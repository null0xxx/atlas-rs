"""M0 Task 3. Generated controls outside the sandbox. No Q2 verdict."""
import os
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parent))
from common import run, scratch

NAME = 'test_double'
FAULT = 'wrong double result'


def junit(report, code, case, runner):
    root = ET.fromstring(report)
    failed = case == 'wrong'
    empty = case == 'empty'
    if root.tag != 'testsuites' or len(root) != 1:
        raise ValueError('missing or extra suite')
    if runner == 'pytest':
        suite = root[0]
        totals = dict(tests=str(int(not empty)), failures=str(int(failed)), errors='0', skipped='0')
        if (suite.tag != 'testsuite' or len(suite) != int(not empty)
                or any(suite.get(key) != value for key, value in totals.items())):
            raise ValueError('inconsistent pytest counts')
        if empty:
            if code != 5:
                raise ValueError('expected pytest no-tests exit')
            return None
        test = suite[0]
    elif runner == 'node':
        test = root[0]
        if Path(test.get('file', '')).name != 'check.mjs':
            raise ValueError('unexpected Node test file')
    else:
        raise ValueError('unknown JUnit runner')
    # Node emits the filename for our known empty module. This cannot distinguish
    # a real test named after its own file in an arbitrary project.
    expected = 'check.mjs' if empty else NAME
    if (test.tag != 'testcase' or test.get('name') != expected or code != int(failed)
            or len(test) != int(failed)
            or (failed and test[0].tag != 'failure')):
        raise ValueError(f'unexpected JUnit outcome for {case}, exit {code}')
    if failed:
        # Traceback source can contain the marker even when double() raised.
        message = test[0].get('message', '')
        if runner == 'pytest':
            expected = (f'AssertionError: {FAULT}\nassert 9 == 6 ± 6.0e-06\n  \n'
                        '  comparison failed\n  Obtained: 9\n  Expected: 6 ± 6.0e-06')
            if message != expected:
                raise ValueError('missing pytest assertion evidence')
        elif (message != f'{FAULT}\n\n9 !== 6'
              or 'AssertionError [ERR_ASSERTION]' not in (test[0].text or '')):
            raise ValueError('missing Node assertion evidence')
    return None if empty else NAME


def python(root, case):
    source = f'def double(x): return x * {3 if case == "wrong" else 2}\n'
    if case != 'empty':
        source += f'import pytest\ndef {NAME}(): assert double(3) == pytest.approx(6), "{FAULT}"\n'
    (root / 'test_calc.py').write_text(source)
    result = run([os.environ.get('PYTHON', sys.executable), '-IB', '-m', 'pytest',
                  '-p', 'no:cacheprovider', '--junitxml=report.xml', 'test_calc.py'],
                 cwd=root, env=dict(os.environ, PYTEST_DISABLE_PLUGIN_AUTOLOAD='1', PYTEST_ADDOPTS=''))
    return junit((root / 'report.xml').read_bytes(), result.returncode, case, 'pytest')


def typescript(root, case):
    # The Node 22 JUnit report lacks the file attribute used by this control.
    version = run(['node', '--version'], cwd=root, timeout=10, check=True).stdout.strip()
    if not version.startswith('v24.'):
        raise RuntimeError(f'Q2 requires Node 24 for the JUnit file attribute, found {version}')
    factor = 3 if case == 'wrong' else 2
    (root / 'calc.ts').write_text(f'export function double(x: number): number {{ return x * {factor}; }}')
    (root / 'package.json').write_text('{"type":"module"}')
    run(['tsc', '--strict', '--target', 'ES2022', '--module', 'ES2022', 'calc.ts'],
        cwd=root, check=True)
    source = """import {test} from 'node:test';
import assert from 'node:assert/strict';
import {double} from './calc.js';
"""
    if case != 'empty':
        source += f"test('{NAME}', () => assert.equal(double(3), 6, '{FAULT}'));"
    (root / 'check.mjs').write_text(source)
    for flag in ('--test-isolation=none', '--experimental-test-isolation=none'):
        if run(['node', flag, '--version'], cwd=root, timeout=10).returncode == 0:
            break
    else:
        raise RuntimeError('Node supports neither test isolation option')
    result = run(['node', '--test', flag, '--test-reporter=junit', 'check.mjs'],
                 cwd=root)
    return junit(result.stdout, result.returncode, case, 'node')


def libtest(report, code, case):
    lines = report.splitlines()
    count = int(case != 'empty')
    failed = int(case == 'wrong')
    status = 'FAILED' if failed else 'ok'
    expected = [f'test {NAME} ... {status}'] if count else []
    summary = (f'test result: {status}. {count - failed} passed; {failed} failed; '
               '0 ignored; 0 measured; 0 filtered out; finished in ')
    if (code != (101 if failed else 0)
            or [s for s in lines if s.startswith('running ')] != [f'running {count} test' + ('' if count else 's')]
            or [s for s in lines if s.startswith('test ') and not s.startswith('test result:')] != expected
            or len([s for s in lines if s.startswith('test result:')]) != 1
            or not any(s.startswith(summary) for s in lines)
            or (failed and f"assertion `left == right` failed: {FAULT}\n  left: 9\n right: 6\n" not in report)):
        raise ValueError(f'unexpected libtest outcome for {case}, exit {code}')
    return NAME if count else None


def rust(root, case):
    (root / 'Cargo.toml').write_text("""[package]
name = "sample"
version = "0.1.0"
edition = "2024"
[dependencies]
serde_json = "=1.0.157"
""")
    (root / 'src').mkdir()
    source = f'pub fn double(x: i32) -> i32 {{ x * {3 if case == "wrong" else 2} }}\n'
    if case != 'empty':
        source += f'''#[test]
fn {NAME}() {{
    let expected: i32 = serde_json::from_str("6").unwrap();
    assert_eq!(double(3), expected, "{FAULT}");
}}
'''
    (root / 'src/lib.rs').write_text(source)
    result = run(['cargo', 'test', '--offline', '--lib', '--color=never', '--', '--format=pretty'],
                 cwd=root, env=dict(os.environ, CARGO_TARGET_DIR=str(root / 'target')))
    return libtest(result.stdout, result.returncode, case)


def control(language):
    runner = {'python': python, 'typescript': typescript, 'rust': rust}[language]
    names = []
    for case in ('correct', 'wrong', 'empty', 'correct'):
        with scratch() as root:
            names.append(runner(root, case))
    return tuple(names)


if __name__ == '__main__':
    if sys.argv[1:] != ['--controls']:
        sys.exit('Q2 not measured. Only --controls is available outside the sandbox.')
    for language in ('python', 'typescript', 'rust'):
        print(language, control(language))
    print('Generated controls only. Q2 not measured.')
