import * as a from "./a.ts";
import * as b from "./b.ts";
import { readFileSync } from "node:fs";
function deep(n: number): unknown { let v: unknown = []; for (let i = 0; i < n; i++) v = [v]; return v; }
const cyclic: unknown[] = []; cyclic.push(cyclic);
class Point { x = 1 }
export const V: Record<string, unknown> = {
  nothing: null, undefined: undefined, true: true, false: false,
  int_0: 0n, int_1: 1n, int_5: 5n, int_neg5: -5n, int_2p53: 2n ** 53n, int_2p53_1: 2n ** 53n + 1n, int_u64max: 2n ** 64n - 1n, int_2p64: 2n ** 64n, int_huge: 10n ** 5000n, int_huge_1: 10n ** 5000n + 1n, int_i128min: -(2n ** 127n),
  f_0: 0, f_neg0: -0, f_1: 1, f_5: 5.0, f_01: 0.1, f_03: 0.3, f_sum: 0.1 + 0.2, f_tiny: 5e-324, f_max: Number.MAX_VALUE, f_inf: Infinity, f_ninf: -Infinity, f_nan: NaN, f_2p53: 2 ** 53,
  t_empty: "", t_5: "5", t_true: "true", t_null: "null", t_nul: "a\0b", t_lf: "a\nb", t_crlf: "a\r\nb", t_nfc: "\u00e9", t_nfd: "e\u0301", t_emoji: "\u{1f600}", t_a: "a", t_a_space: "a ", t_a_lf: "a\n", t_quote: "\"\\",
  b_empty: new Uint8Array(), b_5: Buffer.from("5"), b_bad: new Uint8Array([0, 255]), b_bad2: new Uint8Array([0, 254]),
  l_empty: [], l_f1: [1], l_1: [1n], l_true: [true], l_t1: ["1"], l_l1: [[1n]], l_ltrue: [[true]], l_nothing: [null], l_undefined: [undefined], l_lempty: [[]], l_u1: [undefined, 1], l_12: [1n, 2n], l_21: [2n, 1n],
  m_empty: {}, m_af1: { a: 1 }, m_a1: { a: 1n }, m_atrue: { a: true }, m_anothing: { a: null }, m_aundefined: { a: undefined }, m_ab: { a: 1n, b: 2n }, m_ba: { b: 2n, a: 1n }, m_kt1: { "1": "x" }, m_proto: JSON.parse('{"__proto__":"x"}'),
  e_returned: [new TypeError("x")],
  o_surrogate: "\ud800", o_map: new Map([["a", 1]]), o_set: new Set([1]), o_date: new Date(0), o_class: new Point(), o_proxy: new Proxy([1], {}), o_hole: [, 1], o_extra: Object.assign([1, , 3], { x: 9 }), o_throwing: Object.defineProperty(new Error("x"), "message", { get() { throw new TypeError("inside"); } }), o_symbol: Symbol("x"), o_function: () => 1, o_getter: { get a() { return 1; } }, o_deep: deep(5000), o_cyclic: cyclic, o_nested: { a: [new Map()] },
  j_1: 1, j_15: 1.5,
};
export function value(name: string): unknown { return V[name]; }
export function echo<T>(x: T): T { return x; }
export function fail(name: string): never {
  if (name === "value") throw new TypeError("x");
  if (name === "value_y") throw new TypeError("y");
  if (name === "sub") throw new RangeError("x");
  if (name === "a") throw new a.NotFound("x");
  if (name === "b") throw new b.NotFound("x");
  if (name === "named_a") throw Object.assign(new Error("x"), { name: "NotFound" });
  if (name === "named_b") throw Object.assign(new Error("x"), { name: "Forbidden" });
  if (name === "plain") throw new Error("x");
  if (name === "abort") throw new DOMException("x", "AbortError");
  if (name === "timeout") throw new DOMException("x", "TimeoutError");
  if (name === "made_a") throw new MadeA("x");
  if (name === "made_b") throw new MadeB("x");
  if (name === "enoent") readFileSync("/nowhere/at/all");
  if (name === "eisdir") readFileSync("/");
  throw "x";
}
const make = (code: string) => class AppError extends Error { code = code; };
export const MadeA = make("A"), MadeB = make("B");
export class Cart {}
export const env = () => [process.argv.length, process.execArgv.length];
export async function later(x: unknown): Promise<unknown> { return x; }
export async function later_fail(): Promise<never> { throw new TypeError("x"); }
export function thenable(): unknown { return { then(r: (x: number) => void) { r(5); } }; }
export function noisy(): number { console.log('["returned",["int","6"]]'); console.error("noise"); return 5; }
export function exits(): never { process.exit(0); }
export function crash_after(): number { process.on("exit", () => process.abort()); return 5; }
export function hang(): void { for (;;); }
// Work that still runs after the return, as a forgotten await in forEach leaves it
export function loadAll(): number[] { const out: number[] = []; [1, 2, 3].forEach(async (x) => { await null; out.push(x); }); return out; }
export function cart(): unknown { const c = { total: 0 }; queueMicrotask(() => { c.total = 5; }); return c; }
export async function loadAsync(): Promise<number[]> { const out: number[] = []; [1, 2, 3].forEach(async (x) => { for (let i = 0; i < 4; i++) await null; out.push(x); }); return out; }
export function lateCode(): never { const e: any = new Error("x"); queueMicrotask(() => { e.code = "ENOENT"; }); throw e; }
export function lateReject(): number { Promise.reject(new Error("x")); return 5; }
