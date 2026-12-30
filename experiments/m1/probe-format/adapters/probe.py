# PROTOTYPE, throwaway. argv: report-file request-file project-root module function
# Everything the adapter needs is imported before the project gets on the path.
import sys, struct, importlib, inspect, ast, asyncio, os
report, request, root, module, name = sys.argv[1:6]

def enc(v, depth=0, seen=()):
    if depth > 40 or id(v) in seen: return ["other", "too deep or cyclic"]
    t = type(v)
    if v is None: return ["nothing"]
    if t is bool: return ["bool", "true" if v else "false"]
    if t is int: return ["int", ("-" if v < 0 else "") + format(abs(v), "x")]
    if t is float: return ["f64", "nan" if v != v else struct.pack(">d", v).hex()]
    if t is str:
        try: return ["text", v.encode("utf-8").hex()]
        except UnicodeEncodeError: return ["other", "text that is not Unicode"]
    if t is bytes: return ["bytes", v.hex()]
    seen = seen + (id(v),)
    if t is list: return ["list", [enc(x, depth + 1, seen) for x in v]]
    if t is dict: return ["map", [[enc(k, depth + 1, seen), enc(x, depth + 1, seen)] for k, x in v.items()]]
    if issubclass(t, BaseException): return err(v)      # not isinstance: a Mock can claim a class
    return ["other", t.__module__ + "." + t.__qualname__]

def err(e):
    try: message = str(e)
    except Exception: message = "(no message)"
    return ["error", (type(e).__module__ + "." + type(e).__qualname__).encode("utf-8", "surrogatepass").hex(),
            message.encode("utf-8", "surrogatepass").hex()]

def dec(v):
    k = v[0]
    if k == "nothing": return None
    if k == "bool": return v[1] == "true"
    if k == "int": return int(v[1], 16)
    if k == "f64": return float("nan") if v[1] == "nan" else struct.unpack(">d", bytes.fromhex(v[1]))[0]
    if k == "text": return bytes.fromhex(v[1]).decode()
    if k == "bytes": return bytes.fromhex(v[1])
    if k == "list": return [dec(x) for x in v[1]]
    if k == "map": return {dec(a): dec(b) for a, b in v[1]}
    raise SystemExit("cannot pass " + k)

def dump(x): return x if isinstance(x, bytes) else (
    b"[" + b",".join(dump(y) for y in x) + b"]" if isinstance(x, list) else b'"' + x.encode() + b'"')

args = [dec(a) for a in ast.literal_eval(open(request).read())]
out = open(report, "wb", buffering=0)
sys.path[0] = root
# What the adapter loaded must not hide a project module of the same name. The adapter keeps its own references.
for x in list(sys.modules):
    top = os.path.join(root, x.split(".")[0])
    if x != "__main__" and (os.path.exists(top + ".py") or os.path.isdir(top)): del sys.modules[x]
m = importlib.import_module(module)
if not os.path.realpath(getattr(m, "__file__", None) or "/").startswith(os.path.realpath(root) + os.sep):
    out.write(b'["elsewhere"]\n'); raise SystemExit(7)      # the standard library answered for the project's module
ns = vars(m)
if name not in ns:                       # never getattr: a module __getattr__ may answer instead
    out.write(b'["missing"]\n'); raise SystemExit(7)
f = ns[name]
code = getattr(inspect.unwrap(f), "__code__", None)
out.write(b'["reached","' + (code.co_filename if code else m.__file__).encode().hex().encode() + b'"]\n')
try:
    kind = "raised"; r = f(*args); kind = "returned"
    if inspect.iscoroutine(r): kind = "raised-awaited"; r = asyncio.run(r); kind = "awaited"
except BaseException as e: r = e
try: line = [kind, enc(r)]                    # outside the try above: a fault of the encoder is not an error of the function
except BaseException as e: line = [kind, ["other", "cannot be read"]]
out.write(dump(line) + b"\n")
