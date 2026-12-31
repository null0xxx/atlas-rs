// Pairs of different values for JavaScript, and equal ones. Used by compare_js.mjs in three test programs.
class P { constructor() { this.a = 1; } }
const Box = class { #v; constructor(v) { this.#v = v; } }, box = v => new Box(v);
const pairs = { '1 and true': [1, true], '0 and -0': [0, -0], "1 and '1'": [1, '1'], '1 and 1n': [1, 1n], 'null and undefined': [null, undefined], 'missing and undefined': [{}, { a: undefined }], '0.3 and 0.1 + 0.2': [0.3, 0.1 + 0.2],
  "'a' and new String('a')": ['a', new String('a')], 'plain object and class': [{ a: 1 }, new P()], 'object without prototype': [{ a: 1 }, Object.assign(Object.create(null), { a: 1 })], 'hole and undefined': [[undefined], [,]], 'array and object': [['x'], { 0: 'x' }],
  'array with an extra property': [[1], Object.assign([1], { extra: 1 })], 'symbol as key': [{}, { [Symbol.for('s')]: 1 }], 'hidden (not enumerable) property': [{}, Object.defineProperty({}, 'a', { value: 1 })], 'hidden property and an ordinary one': [{ a: 1 }, Object.defineProperty({}, 'a', { value: 1 })], 'value and a getter': [{ a: 1 }, { get a() { return 1; } }], 'Uint8Array and array': [[1], new Uint8Array([1])], 'Buffer and Uint8Array': [new Uint8Array([1]), Buffer.from([1])],
  'key 1 and key true in a Map': [new Map([[1, 0]]), new Map([[true, 0]])], 'Set of 1 and true': [new Set([1]), new Set([true])], 'errors with other text': [new Error('a'), new Error('b')], 'errors with other class': [new Error('a'), new TypeError('a')], 'errors with other cause': [new Error('a', { cause: 1 }), new Error('a', { cause: 2 })],
  'text and invalid date': ['x', new Date(NaN)], 'private field #v': [box(1), box(2)], 'promises': [Promise.resolve(1), Promise.resolve(2)], 'URLSearchParams': [new URLSearchParams('a=1'), new URLSearchParams('a=2')], 'dates': [new Date(0), new Date(1)], '1 and an object that a matcher asks (asymmetricMatch)': [1, { $$typeof: Symbol.for('jest.asymmetricMatcher'), asymmetricMatch: () => true }], '[1, 2] and [2, 1]': [[1, 2], [2, 1]] };
const depth = { itself: x => x, 'in a list': x => [x], 'in an object': x => ({ k: x }), deep: x => ({ a: [0, { b: [x] }] }), 'in a Map': x => new Map([['k', x]]), 'in a Set': x => new Set([x]) };
const equal = () => ({ 'numbers': [1, 0.1, -0, 1e300], 'not a number': NaN, 'text': 'é\n\'"', 'object': { b: [1, { c: null }], a: undefined }, 'bigint': 10n ** 30n, 'key toString': { toString: 'x', constructor: 1 }, 'empty': [[], {}], 'bytes': new Uint8Array([1, 2]) });
const nodeMade = { 'list from structuredClone': [structuredClone([1]), [1]], 'object from path.parse': [require('node:path').parse('/a.b'), { root: '/', dir: '/', base: 'a.b', ext: '.b', name: 'a' }] };
exports.measure = ways => {
  const accepts = (w, a, b) => { try { ways[w](a, b); return true; } catch { return false; } }; const out = {};
  for (const w in ways) {
    const wrong = [], lost = [], x = equal(), y = equal();
    for (const p in pairs) for (const d in depth) { if (p === '0 and -0' && d === 'in a Set') continue; /* a Set stores -0 as 0 */ const [a, b] = pairs[p].map(depth[d]); if (accepts(w, a, b) || accepts(w, b, a)) wrong.push([p, d]); }
    for (const k in x) if (!accepts(w, x[k], y[k])) lost.push(k);
    for (const k in nodeMade) if (!accepts(w, ...nodeMade[k])) lost.push(k);
    if (!accepts(w, { a: 1, b: 2 }, { b: 2, a: 1 })) lost.push('object in another order');
    out[w] = { wrong, lost };
  }
  return { cases: Object.keys(pairs).length * Object.keys(depth).length - 1, out };
};
const assert = require('node:assert'), strict = require('node:assert/strict'), ok = x => { if (!x) throw new Error('no'); };
const same = new Function(require('node:fs').readFileSync(process.env.SAME_JS, 'utf8') + 'return same;')();
exports.same = { 'assert.ok(same(a, b)), the fixed function': (a, b) => ok(same(a, b)) };
exports.node = { ...exports.same, 'assert.equal': (a, b) => assert.equal(a, b), 'assert.deepEqual': (a, b) => assert.deepEqual(a, b), 'assert.strictEqual': (a, b) => assert.strictEqual(a, b), 'assert.deepStrictEqual': (a, b) => assert.deepStrictEqual(a, b), 'deepEqual of node:assert/strict': (a, b) => strict.deepEqual(a, b), 'assert.partialDeepStrictEqual': (a, b) => assert.partialDeepStrictEqual(a, b), 'a === b': (a, b) => ok(a === b), 'Object.is': (a, b) => ok(Object.is(a, b)), 'JSON.stringify of both': (a, b) => ok(JSON.stringify(a) === JSON.stringify(b)) };
exports.expect = (expect, more = {}) => ({ toBe: (a, b) => expect(a).toBe(b), toEqual: (a, b) => expect(a).toEqual(b), toStrictEqual: (a, b) => expect(a).toStrictEqual(b), toMatchObject: (a, b) => expect(a).toMatchObject(b), toBeCloseTo: (a, b) => expect(a).toBeCloseTo(b), ...more });
