"""PROTOTYPE for ticket M1-53 (X10): which comparisons of Python keep nearly equal values apart, at several depths. Run it with a Python that has pytest and numpy."""
import collections, copy, dataclasses, decimal, enum, json, pathlib, pickle, sys, unittest
import numpy, pytest
ns = {}; exec((pathlib.Path(__file__).parent / "same.py.txt").read_text(), ns); same = ns["same"]
class E(enum.IntEnum): ONE = 1
class S(str): pass
class Loose:
    def __eq__(self, o): return True
    __hash__ = object.__hash__
N = collections.namedtuple("N", "a")
@dataclasses.dataclass(frozen=True)
class D: v: object
part = [1]
PAIRS = {"1 and True": (1, True), "0 and False": (0, False), "5 and 5.0": (5, 5.0), "0.0 and -0.0": (0.0, -0.0), "0.3 and 0.1 + 0.2": (0.3, 0.1 + 0.2), "2**53 + 1 and 2.0**53": (2**53 + 1, 2.0**53),
 "1 and '1'": (1, "1"), "'a' and b'a'": ("a", b"a"), "None and False": (None, False), "list and tuple": ([1], (1,)), "bytes and bytearray": (b"a", bytearray(b"a")), "set and frozenset": ({1}, frozenset({1})),
 "key 1 and key True": ({1: "a"}, {True: "a"}), "dict and OrderedDict": ({"a": 1}, collections.OrderedDict(a=1)), "tuple and namedtuple": ((1,), N(1)), "1 and member of an IntEnum": (1, E.ONE), "text and its subclass": ("a", S("a")),
 "5 and Decimal(5)": (5, decimal.Decimal(5)), "5 and numpy.int64(5)": (5, numpy.int64(5)), "1 and an object that equals everything": (1, Loose()), "[1, 2] and [2, 1]": ([1, 2], [2, 1]), "'é' in two spellings": ("\u00e9", "e\u0301")}
DEPTH = {"itself": lambda x: x, "in a list": lambda x: [x], "in a map": lambda x: {"k": x}, "as a key": lambda x: {x: 0}, "deep": lambda x: {"a": [(0, {"b": [x]})]}, "in a dataclass": lambda x: D(x)}
EQUAL = {"whole number": 10**30, "floats": [0.1, -0.0, 1e300], "not a number": float("nan"), "text": "\u00e9\n'\"", "map": {"b": [1, (2, None)], "a": b"x"}, "empty": [[], {}, ()], "true": True}
T = unittest.TestCase()
def ok(x): assert x
WAYS = {"assert a == b": lambda a, b: ok(a == b), "assert a is b": lambda a, b: ok(a is b), "assert type(a) is type(b) and a == b": lambda a, b: ok(type(a) is type(b) and a == b), "assert repr(a) == repr(b)": lambda a, b: ok(repr(a) == repr(b)),
 "assert json.dumps(a) == json.dumps(b)": lambda a, b: ok(json.dumps(a) == json.dumps(b)), "assert pickle.dumps(a) == pickle.dumps(b)": lambda a, b: ok(pickle.dumps(a) == pickle.dumps(b)), "assert a == pytest.approx(b)": lambda a, b: ok(a == pytest.approx(b)),
 "self.assertEqual": T.assertEqual, "self.assertIs": T.assertIs, "self.assertAlmostEqual": T.assertAlmostEqual, "self.assertCountEqual": T.assertCountEqual, "numpy.testing.assert_equal": numpy.testing.assert_equal, "assert same(a, b), the fixed function": lambda a, b: ok(same(a, b))}
def accepts(way, a, b):
    try: WAYS[way](a, b); return True
    except Exception: return False
values = [(p, d, f(a), f(b)) for p, (a, b) in PAIRS.items() for d, f in DEPTH.items() if d != "as a key" or all(getattr(x, "__hash__", None) for x in (a, b))]
print(f"## Python {sys.version.split()[0]}, pytest {pytest.__version__}, numpy {numpy.__version__}\n\n{len(PAIRS)} pairs of different values, {len(values)} with depth. {len(EQUAL)} equal values, built twice.\n\n| Way | Different values accepted | First ones | Equal values refused |\n| --- | --- | --- | --- |")
strict = []
for w in WAYS:
    wrong = [f"{p} ({d})" for p, d, a, b in values if accepts(w, a, b) or accepts(w, b, a)]
    lost = [k for k, v in EQUAL.items() if not accepts(w, v, pickle.loads(pickle.dumps(v)))] + ([] if accepts(w, [part, part], [[1], [1]]) else ["same part twice"]) + ([] if accepts(w, {"a": 1, "b": 2}, {"b": 2, "a": 1}) else ["map in another order"])
    if not wrong: strict.append(w)
    names = list(dict.fromkeys(x.split(" (")[0] for x in wrong)); print(f"| `{w}` | {len(wrong)} | {', '.join(names[:9])}{' and more' if len(names) > 9 else ''} | {', '.join(lost)} |")
print("\nStrict at every depth tried:", strict)
good = "assert same(a, b), the fixed function" in strict and "assert a == b" not in strict and accepts("assert same(a, b), the fixed function", [part, part], [[1], [1]]) and all(accepts("assert same(a, b), the fixed function", v, pickle.loads(pickle.dumps(v))) for v in EQUAL.values())
print("RESULT", "holds" if good else "FAILS"); sys.exit(not good)
