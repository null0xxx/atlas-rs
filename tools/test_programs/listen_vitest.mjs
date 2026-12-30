// Listener for Vitest: --reporter=<this file>
import { openSync, writeSync } from 'node:fs';
const out = openSync(process.env.LISTEN_OUT, 'a'), put = e => writeSync(out, JSON.stringify(e) + '\n');
export default class {
  onInit(v) {                                     // such a filter drops errors before any reporter sees them
    if ([v, ...v.projects].some(p => p.config.onUnhandledError)) put({ kind: 'outside', state: 'hidden', where: 'the settings can hide errors' });
  }
  onTestCaseResult(t) {
    const r = t.result(), d = t.diagnostic() ?? {};
    put({ kind: 'test', id: t.id, file: t.module.moduleId, name: t.fullName, state: r.state, part: 'call', repeats: d.retryCount ?? 0, again: d.repeatCount ?? 0, mode: t.options.mode });
  }
  onTestSuiteResult(s) { this.group(s, s.fullName, s.module.moduleId); }
  onTestModuleEnd(m) { this.group(m, m.moduleId, m.moduleId); }
  group(g, where, file) {
    for (const e of g.errors()) put({ kind: 'outside', state: 'failed', where, file, text: String(e.message).slice(0, 80) });
    // A skipped group is not written down. Vitest calls it so also when only the name pattern left its tests out, and a skipped test is reported itself.
  }
  onTestRunEnd(_, errors, reason) {
    for (const e of errors) put({ kind: 'outside', state: 'failed', where: 'unhandled', text: String(e.message).slice(0, 80) });
    put({ kind: 'end', reason });
  }
}
