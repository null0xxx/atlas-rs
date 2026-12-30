import unittest.mock, collections, datetime, decimal, enum, json, os, sys, functools
from . import a, b
class Color(enum.IntEnum): RED = 5
class Str(str): pass
def deep(n):
    v = []
    for _ in range(n): v = [v]
    return v
class Bad: 
    def __str__(self): return 1/0
cyclic = []; cyclic.append(cyclic)
V = {
 "nothing": None, "true": True, "false": False,
 "int_0": 0, "int_1": 1, "int_5": 5, "int_neg5": -5, "int_2p53": 2**53, "int_2p53_1": 2**53+1, "int_u64max": 2**64-1, "int_2p64": 2**64, "int_huge": 10**5000, "int_huge_1": 10**5000+1, "int_i128min": -2**127,
 "f_0": 0.0, "f_neg0": -0.0, "f_1": 1.0, "f_5": 5.0, "f_01": 0.1, "f_03": 0.3, "f_sum": 0.1+0.2, "f_tiny": 5e-324, "f_max": 1.7976931348623157e308, "f_inf": float("inf"), "f_ninf": float("-inf"), "f_nan": float("nan"), "f_2p53": 2.0**53,
 "t_empty": "", "t_5": "5", "t_true": "true", "t_null": "null", "t_nul": "a\0b", "t_lf": "a\nb", "t_crlf": "a\r\nb", "t_nfc": "\u00e9", "t_nfd": "e\u0301", "t_emoji": "\U0001f600", "t_a": "a", "t_a_space": "a ", "t_a_lf": "a\n", "t_quote": "\"\\",
 "b_empty": b"", "b_5": b"5", "b_bad": b"\x00\xff", "b_bad2": b"\x00\xfe",
 "l_empty": [], "l_1": [1], "l_true": [True], "l_f1": [1.0], "l_t1": ["1"], "l_l1": [[1]], "l_ltrue": [[True]], "l_nothing": [None], "l_lempty": [[]], "l_12": [1, 2], "l_21": [2, 1],
 "m_empty": {}, "m_a1": {"a": 1}, "m_atrue": {"a": True}, "m_af1": {"a": 1.0}, "m_anothing": {"a": None}, "m_ab": {"a": 1, "b": 2}, "m_ba": {"b": 2, "a": 1}, "m_k1": {1: "x"}, "m_kt1": {"1": "x"}, "m_proto": {"__proto__": 1},
 "e_returned": [ValueError("x")],
 "o_mock": unittest.mock.Mock(spec=ValueError), "o_badstr": [Bad()],
 "o_surrogate": "\ud800", "o_tuple": (1, 2), "o_set": {1}, "o_decimal": decimal.Decimal("1.0"), "o_date": datetime.date(2026, 1, 1), "o_enum": Color.RED, "o_str": Str("a"), "o_ordered": collections.OrderedDict(a=1), "o_bytearray": bytearray(b"5"), "o_deep": deep(5000), "o_cyclic": cyclic, "o_nested": {"a": [(1,)]},
}
def value(name): return V[name]
def echo(x): return x
def fail(name):
    if name == "value": raise ValueError("x")
    if name == "value_y": raise ValueError("y")
    if name == "sub": json.loads("{")
    if name == "a": raise a.NotFound("x")
    if name == "b": raise b.NotFound("x")
    if name == "key": raise KeyError("x")
@functools.cache
def cached(x): return x
async def later(x): return x
def noisy():
    print('["returned",["int","6"]]'); sys.stderr.write("noise\n"); return 5
def exits(): os._exit(0)
def quits(): sys.exit(0)
def crash_after():
    import atexit; atexit.register(lambda: os.abort()); return 5
async def later_fail(): raise ValueError("x")
def coro(): return later(5)
class Broken(Exception):
    def __str__(self): raise IndexError("inside")
def broken(): return Broken()
def twice(): os.fork(); return 5
notfn = 5
def needs_two(a, b): return 5
def own_type_error(): raise TypeError("x")
def quit_with(n): sys.exit(n)
def main(argv=None):
    import argparse; p = argparse.ArgumentParser(); p.add_argument("files", nargs="*"); return len(p.parse_args(argv).files)
def hang(): 
    while True: pass
def __getattr__(name):          # a fallback that answers for anything missing
    if name.startswith("__"): raise AttributeError(name)
    return lambda *a: 5
def deco(f):
    @functools.wraps(f)
    def w(*a, **k): return f(*a, **k)
    return w
@deco
def deco_two(a, b): return 5
@deco
async def deco_later(a, b): return 5
class Api(Exception):
    def __init__(self, code, message): super().__init__(code); self.message = message
def api(): raise Api("E404", "not found")
def api_other(): raise Api("not found", "gone")
