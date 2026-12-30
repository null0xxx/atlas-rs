// PROTOTYPE, throwaway. argv: report-file request-file project-root module function
// An ordinary caller of the project: same argv, normal import, normal call. Everything else happens before or after.
import { openSync, writeSync, readFileSync, realpathSync } from "node:fs";
import path from "node:path";
import { pathToFileURL, fileURLToPath } from "node:url";
import { types } from "node:util";
import Module from "node:module";
const [report, request, root, module, name] = process.argv.slice(2);
process.argv.length = 2;
const hex = (s) => Buffer.from(s, "utf8").toString("hex");
const fd = openSync(report, "ax");                    // must not exist: nobody else reports
const write = (x) => writeSync(fd, JSON.stringify(x) + "\n");
const stop = (why) => { write([why]); process.exit(0); };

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
  if (types.isNativeError(v)) return error(v);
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

const classes = [], open = [];
function error(e) {
  // Identity is asked, not described: is this exactly the class that the example names, with these fields?
  // Class and fields are read now, as a caller would see them. The named classes are loaded and compared later.
  const proto = Object.getPrototypeOf(e), found = [];
  const fit = asked.map(([, , fields]) => fields.every(([p, want]) => { try { return JSON.stringify(enc(e[p])) === JSON.stringify(want); } catch { return false; } }));
  open.push(() => asked.forEach(([label], i) => { const X = classes[i]; found.push([label, typeof X !== "function" || !X.prototype ? "unresolved" : proto === X.prototype && fit[i] ? "yes" : "no"]); }));
  const show = (f) => { try { return String(f()).toWellFormed(); } catch { return "(cannot be read)"; } };
  return ["error", found, hex(show(() => Object.getPrototypeOf(e).constructor.name)), hex(show(() => e.message))];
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

const [args, asked] = JSON.parse(readFileSync(request, "utf8"));
const values = args.map(dec);
const load = (file) => import(pathToFileURL(path.join(root, file)).href);
const m = await load(module);
// A CommonJS module may arrive only as "default", and its functions are called on it. For any other module "default" is a different export.
const cjs = Object.hasOwn(Module._cache, realpathSync(path.join(root, module)));
const holder = [m, cjs ? m.default : undefined].find((x) => x && typeof x === "object" && !types.isProxy(x) && Object.hasOwn(x, name));
if (!holder) stop("missing");
const own = holder[name];
if (typeof own !== "function" || Function.prototype.toString.call(own).startsWith("class")) stop("unfit");
let r, kind = "returned";
try { r = Reflect.apply(own, cjs ? m.default : undefined, values); if (types.isPromise(r)) { kind = "raised-awaited"; r = await r; kind = "awaited"; } }
catch (e) { if (kind === "returned") kind = "raised"; r = e; }
// Read at once, before anything else is awaited: work of the project that still runs may change the value afterwards.
let line;
try { line = [kind, enc(r)]; } catch { line = [kind, ["other", "cannot be read"]]; }

// Where the function was defined. Only V8's inspector tells it.
const { Session } = await import("node:inspector");
const scripts = new Map(), session = new Session();
session.connect();
session.on("Debugger.scriptParsed", (x) => scripts.set(x.params.scriptId, x.params.url));
session.post("Debugger.enable");
let at = "";
globalThis.__x5 = own;
session.post("Runtime.evaluate", { expression: "globalThis.__x5" }, (_, x) =>
  session.post("Runtime.getProperties", { objectId: x.result.objectId, ownProperties: true }, (_, p) => {
    const l = p?.internalProperties?.find((q) => q.name === "[[FunctionLocation]]"), url = l && scripts.get(l.value.value.scriptId);
    if (url?.startsWith("file:")) at = realpathSync(fileURLToPath(url));
  }));
delete globalThis.__x5; session.disconnect();
write(["reached", hex(at)]);
for (const [, definition] of asked) {
  const [file, cls] = definition.includes("#") ? definition.split("#") : [null, definition];
  let X; try { X = file ? (await load(file))[cls] : globalThis[cls]; } catch {}
  classes.push(X);
}
for (const f of open) f();
write(line);
