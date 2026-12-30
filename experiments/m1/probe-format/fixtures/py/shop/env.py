import sys
def seen(): return [len(sys.argv), sorted(sys.modules), sys.path[0], sys.getrecursionlimit(), len(getattr(sys, "orig_argv", "12"))]
