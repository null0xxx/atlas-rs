// Listener for node:test: --test-reporter=<this file> --test-reporter-destination=stdout
import { resolve } from 'node:path';
import { openSync, writeSync } from 'node:fs';
const out = openSync(process.env.LISTEN_OUT, 'a'), put = e => writeSync(out, JSON.stringify(e) + '\n');
export default async function* (source) {
  const open = [];                                // a test announces its start before its parts, so this is the path of names
  for await (const { type, data: d } of source) {
    if (type === 'test:start') { open.length = d.nesting; open[d.nesting] = d.name; }
    if (type === 'test:pass' || type === 'test:fail') {
      const path = [...open.slice(0, d.nesting), d.name];
      const state = d.skip !== undefined ? 'skipped' : d.todo !== undefined ? 'todo' : type === 'test:pass' ? 'passed' : 'failed';
      put({ kind: 'test', tree: true, file: d.file, id: path.join(' > '), name: path.join(' '), state, part: d.nesting === 0 && resolve(d.name) === d.file ? 'file' : d.details?.type ?? 'test', cause: d.details?.error?.failureType });
    }
    if (type === 'test:summary' && !d.file) put({ kind: 'end', ok: d.success });
  }
}
