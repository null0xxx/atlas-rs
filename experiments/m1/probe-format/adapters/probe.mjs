// PROTOTYPE, throwaway. argv: report-file request-file project-root module function
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL, fileURLToPath } from "node:url";
import { types } from "node:util";
import Module from "node:module";
import { Session } from "node:inspector";
const [report, request, root, module, name] = process.argv.slice(2);
const hex = (s) => Buffer.from(s, "utf8").toString("hex");
const write = (x) => fs.appendFileSync(report, JSON.stringify(x) + "\n");

// Where a function was defined. Only V8's inspector tells it.
const scripts = new Map(), session = new Session();
session.connect();
session.on("Debugger.scriptParsed", (m) => scripts.set(m.params.scriptId, m.params.url));
session.post("Debugger.enable");
function where(f) {
  let found = "builtin";
  globalThis.__x5 = f;
  session.post("Runtime.evaluate", { expression: "globalThis.__x5" }, (e, r) => {
    session.post("Runtime.getProperties", { objectId: r.result.objectId, ownProperties: true }, (e2, p) => {
      const l = p?.internalProperties?.find((q) => q.name === "[[FunctionLocation]]");
      if (l) {
        const url = scripts.get(l.value.value.scriptId) ?? "";
        found = (url.startsWith("file:") ? path.relative(root, fileURLToPath(url)) : url) + ":" + l.value.value.lineNumber + ":" + l.value.value.columnNumber;
      }
    });
  });
  delete globalThis.__x5;
  return found;
}
function enc(v, depth = 0, seen = []) {
  if (depth > 40 || seen.includes(v)) return ["other", "too deep or cyclic"];
  if (v === null) return ["nothing"];
  if (v === undefined) return ["undefined"];
  switch (typeof v) {
    case "boolean": return ["bool", String(v)];
    case "bigint": return ["int", v.toString(16)];
    case "number": {
      if (Number.isNaN(v)) return ["f64", "nan"];
      const b = Buffer.alloc(8); b.writeDoubleBE(v); return ["f64", b.toString("hex")];
    }
    case "string": return v.isWellFormed() ? ["text", hex(v)] : ["other", "text that is not Unicode"];
    case "object": break;
    default: return ["other", typeof v];
  }
  if (types.isProxy(v)) return ["other", "Proxy"];
  if (types.isNativeError(v)) return err(v);
  const proto = Object.getPrototypeOf(v);
  if (proto === Uint8Array.prototype || proto === Buffer.prototype) return ["bytes", Buffer.from(v).toString("hex")];
  seen = [...seen, v];
  const d = Object.getOwnPropertyDescriptors(v), keys = Reflect.ownKeys(d);
  const plain = keys.every((k) => typeof k === "string" && "value" in d[k] && (d[k].enumerable || (k === "length" && Array.isArray(v))));
  if (Array.isArray(v) && proto === Array.prototype) {
    if (!plain || keys.length !== v.length + 1 || !keys.every((k) => k === "length" || String(k >>> 0) === k)) return ["other", "array with holes or extra properties"];
    return ["list", Array.from(v, (x) => enc(x, depth + 1, seen))];
  }
  if ((proto === Object.prototype || proto === null) && plain)
    return ["map", keys.map((k) => [enc(k), enc(d[k].value, depth + 1, seen)])];
  return ["other", String(proto?.constructor?.name)];
}
function err(e) {
  if (!types.isNativeError(e)) return enc(e);
  // The class with its place, and the name property: libraries use either one to tell errors apart.
  const c = Object.getPrototypeOf(e).constructor, name = e.name, message = e.message;
  if (typeof c?.name !== "string" || typeof name !== "string" || !name.isWellFormed() || !c.name.isWellFormed()) return ["other", "error without a readable name"];
  return ["error", hex(c.name + "@" + where(c) + " " + name), hex(typeof message === "string" ? message.toWellFormed() : "")];
}
function dec(v) {
  const u = (h) => Buffer.from(h, "hex");
  switch (v[0]) {
    case "nothing": return null;
    case "undefined": return undefined;
    case "bool": return v[1] === "true";
    case "int": return v[1][0] === "-" ? -BigInt("0x" + v[1].slice(1)) : BigInt("0x" + v[1]);
    case "f64": return v[1] === "nan" ? NaN : u(v[1]).readDoubleBE();
    case "text": return u(v[1]).toString("utf8");
    case "bytes": return new Uint8Array(u(v[1]));
    case "list": return v[1].map(dec);
    case "map": return Object.fromEntries(v[1].map(([k, x]) => [dec(k), dec(x)]));   // defines, so "__proto__" stays a key
  }
  throw new Error("cannot pass " + v[0]);
}
const args = JSON.parse(fs.readFileSync(request, "utf8")).map(dec);
const m = await import(pathToFileURL(path.join(root, module)).href);
// A CommonJS module may arrive only as "default". For any other module "default" is a different export. Own properties only, so that no prototype or Proxy answers instead.
const cjs = Object.hasOwn(Module._cache, fs.realpathSync(path.join(root, module)));
const own = [m, cjs ? m.default : undefined].filter((x) => x && typeof x === "object" && !types.isProxy(x) && Object.hasOwn(x, name)).map((x) => x[name])[0];
if (typeof own !== "function") { write(["missing"]); process.exit(7); }
write(["reached", hex(where(own))]);
let r, kind = "returned";
try { r = own(...args); if (types.isPromise(r)) { kind = "raised-awaited"; r = await r; kind = "awaited"; } }
catch (e) { if (kind === "returned") kind = "raised"; r = e; }
let line;                                      // outside the try above: a fault of the encoder is not an error of the function
try { line = [kind, enc(r)]; } catch { line = [kind, ["other", "cannot be read"]]; }
write(line);
session.disconnect();
