"""Listener for unittest. Use `python listen_unittest.py module.Class.test` in place of `python -m unittest module.Class.test`."""
import json, os, sys, unittest
# Everything is taken now, because a test may replace open(), json or the environment while it runs.
OUT = os.open(os.environ["LISTEN_OUT"], os.O_WRONLY | os.O_CREAT | os.O_APPEND)
def put(_write=os.write, _text=json.JSONEncoder().encode, _out=OUT, **e): _write(_out, (_text(e) + "\n").encode())
class Result(unittest.TextTestResult):
    def say(self, test, state):
        if isinstance(test, unittest.TestCase) and type(test).__module__ != "unittest.loader": put(kind="test", id=test.id(), name=test.id(), state=state, part="call")
        else: put(kind="outside", state=state, where=str(test))        # shared setup, or a text that could not be loaded
    def addSuccess(self, t): super().addSuccess(t); self.say(t, "passed")
    def addFailure(self, t, e): super().addFailure(t, e); self.say(t, "failed")
    def addError(self, t, e): super().addError(t, e); self.say(t, "failed")
    def addSkip(self, t, r): super().addSkip(t, r); self.say(getattr(t, "test_case", t), "skipped")
    def addExpectedFailure(self, t, e): super().addExpectedFailure(t, e); self.say(t, "expected failure")
    def addUnexpectedSuccess(self, t): super().addUnexpectedSuccess(t); self.say(t, "unexpected pass")
    def addSubTest(self, t, s, e):
        super().addSubTest(t, s, e)
        if e: self.say(t, "failed")
    def stopTestRun(self): super().stopTestRun(); put(kind="end")
if __name__ == "__main__":
    sys.path[0] = os.getcwd()                     # as `python -m unittest` does
    try: unittest.main(module=None, testRunner=unittest.TextTestRunner(resultclass=Result, verbosity=2))
    except unittest.SkipTest: put(kind="outside", state="skipped", where="whole file"); raise    # unittest itself ends with a traceback here
