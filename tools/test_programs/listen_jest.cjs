// Listener for Jest: --reporters=<this file>
const { openSync, writeSync } = require('node:fs');
const out = openSync(process.env.LISTEN_OUT, 'a'), put = e => writeSync(out, JSON.stringify(e) + '\n');
module.exports = class {
  onTestFileResult(test, r) {
    // Jest lists the tests that the name pattern left out as pending, like a skipped one. The caller compares names.
    for (const t of r.testResults) put({ kind: 'test', file: r.testFilePath, id: t.fullName, name: t.fullName, state: t.status, part: 'call', repeats: (t.invocations ?? 1) - 1 });
    if (r.testExecError || r.failureMessage && !r.testResults.some(t => t.status === 'failed')) put({ kind: 'outside', state: 'failed', file: r.testFilePath, where: r.testFilePath, text: String(r.failureMessage).slice(0, 200) });
  }
  onRunComplete(_, r) {
    if (r.runExecError) put({ kind: 'outside', state: 'failed', where: 'run' });
    put({ kind: 'end', ok: r.success });
  }
};
