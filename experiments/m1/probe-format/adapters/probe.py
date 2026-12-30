# PROTOTYPE, throwaway. argv: report-file request-file project-root module function
# An ordinary caller of the project: same modules, same argv, normal import. Everything else happens before or after.
import sys
def main():
    bare = set(sys.modules)
    import struct, json, os, inspect
    for x in set(sys.modules) - bare: del sys.modules[x]     # as in a bare interpreter. The names here stay usable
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
        if issubclass(t, BaseException): return error(v)      # not isinstance: a Mock can claim a class
        return ["other", t.__module__ + "." + t.__qualname__]


    def error(e):
        # Identity is asked, not described: is this exactly the class that the example names, with these fields?
        found = []
        for label, definition, fields in specs:
            place, _, cls = definition.rpartition(".")
            X = vars(sys.modules[place or "builtins"]).get(cls) if (place or "builtins") in sys.modules else None
            if not (isinstance(X, type) and issubclass(X, BaseException)): found.append([label, "unresolved"]); continue
            def field(p):
                try: return enc(str(e) if p == "str()" else getattr(e, p))
                except Exception: return ["other", "no such field"]
            found.append([label, "yes" if type(e) is X and all(field(p) == want for p, want in fields) else "no"])
        try: message = str(e)
        except Exception: message = "(no message)"
        t = type(e)
        return ["error", found, (t.__module__ + "." + t.__qualname__).encode("utf-8", "replace").hex(), message.encode("utf-8", "replace").hex()]

    def dec(v):
        k = v[0]
        if k == "nothing": return None
        if k == "bool": return v[1] == "true"
        if k == "int": return int(v[1], 16)
        if k == "f64": return float("nan") if v[1] == "nan" else struct.unpack(">d", bytes.fromhex(v[1]))[0]
        if k == "text": return bytes.fromhex(v[1]).decode()
        if k == "bytes": return bytes.fromhex(v[1])
        if k == "list": return [dec(x) for x in v[1]]
        if k == "map": 
            d = {dec(a): dec(b) for a, b in v[1]}
            if len(d) != len(v[1]): raise SystemExit("two keys are one in Python")
            return d
        raise SystemExit("cannot pass " + k)

    def dump(x): return x if isinstance(x, bytes) else (
        b"[" + b",".join(dump(y) for y in x) + b"]" if isinstance(x, list) else b'"' + x.encode() + b'"')

    args, specs = json.loads(open(request).read())
    args = [dec(a) for a in args]
    out = open(report, "xb", buffering=0)                    # must not exist: nobody else reports
    def write(x): out.write(json.dumps(x).replace(" ", "").encode() + b"\n")
    sys.argv[1:] = []
    if hasattr(sys, "orig_argv"): sys.orig_argv[2:] = []
    sys.path[0] = root
    __import__(module)
    ns = vars(sys.modules[module])
    if name not in ns: return write(["missing"])             # never getattr: a module __getattr__ may answer instead
    f = g = ns[name]
    while hasattr(g, "__wrapped__"): g = g.__wrapped__
    code = getattr(g, "__code__", None)
    if type(code) is not type(main.__code__): return write(["unfit"])
    write(["reached", os.path.realpath(code.co_filename).encode().hex()])
    # Do the arguments fit, for the function as it is called and for the one that a decorator wraps?
    for follow in (False, True):
        try: s = inspect.signature(f, follow_wrapped=follow)
        except (ValueError, TypeError): continue             # written in C, as functools.cache
        try: s.bind(*args)
        except TypeError: return write(["unfit"])
    async def nothing(): pass
    c = nothing(); c.close()
    kind = "raised"
    try: r = f(*args); kind = "returned"
    except BaseException as e: r = e
    if kind == "returned" and type(r) is type(c):
        try: import asyncio
        except BaseException: return write(["unfit"])        # an ordinary caller could not run it either
        try: r = asyncio.run(r); kind = "awaited"
        except BaseException as e: r = e; kind = "raised-awaited"
    try: line = [kind, enc(r)]
    except BaseException: line = [kind, ["other", "cannot be read"]]
    write(line)
if __name__ == "__main__": main()                            # a child process of the project imports this file again
