"""Listener for pytest. Load it with `-p listen_pytest`. Under pytest-xdist only the main process writes."""
import json, os, pytest
# Everything is taken now, because a test may replace open(), json or the environment while it runs.
OUT = os.open(os.environ["LISTEN_OUT"], os.O_WRONLY | os.O_CREAT | os.O_APPEND)
def put(_write=os.write, _text=json.JSONEncoder().encode, _out=OUT, **e): _write(_out, (_text(e) + "\n").encode())
begun = {}
def plain(report): return report.nodeid.split("::", 1)[-1].split("[")[0]
def where(report):
    """The whole path of the file that ran. The names in the report are relative to the folder of the settings, which can lie anywhere."""
    path = getattr(report, "ran_in", None) or os.path.join(ROOT, report.nodeid.split("::")[0])
    return path if os.path.isfile(path) else None
@pytest.hookimpl(wrapper=True)
def pytest_runtest_makereport(item):
    report = yield
    report.ran_in = str(item.path)
    return report
@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector):
    report = yield
    report.ran_in = str(collector.path)
    return report
def pytest_configure(config):
    global quiet, ROOT
    ROOT = config.rootpath
    quiet = hasattr(config, "workerinput")
def pytest_collectreport(report):
    if quiet or report.outcome == "passed": return
    put(kind="outside", state=report.outcome, file=where(report), where=report.nodeid)
def pytest_internalerror(excrepr):
    put(kind="outside", state="failed", where="internal error")
def pytest_runtest_logreport(report):
    if quiet: return
    if report.when == "setup" and type(report).__name__ == "TestReport":       # the package flaky repeats a test and reports only the last time
        begun[report.nodeid] = begun.get(report.nodeid, 0) + 1
        if begun[report.nodeid] > 1: put(kind="test", runner="pytest", id=report.nodeid, file=where(report), name=plain(report), state="begun again", part="setup")
    state = report.outcome                        # passed, failed, skipped, or rerun from pytest-rerunfailures
    if hasattr(report, "wasxfail"): state = "expected failure" if report.skipped else "unexpected pass"
    put(kind="test", runner="pytest", id=report.nodeid, file=where(report), name=plain(report), state=state, part="subtest" if type(report).__name__ == "SubtestReport" else report.when)
def pytest_sessionfinish(session):
    if not quiet: put(kind="end")
