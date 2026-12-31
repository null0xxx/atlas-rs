"""Linux-only live checks. Arguments: binary, trusted Atlas, trusted AIWorkHub."""
import hashlib
import json
import os
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

binary, atlas, hub = (Path(a).resolve(strict=True) for a in sys.argv[1:])
def require(ok, context):
    if not ok:
        raise RuntimeError(context)

def git(path, *args):
    return subprocess.check_output(["git", "-C", path, *args])

for root, rev in [(atlas,"d66321e6041818658060c9a20f03aeaf040b6032"),(hub,"f71bb61052a8255624a424b92ddcc78264755588")]:
    require(git(root,"rev-parse","HEAD").decode().strip()==rev and not git(root,"status","--porcelain"),"not clean pinned source")

rows={}
def run(label,root,pattern,expected,ram=128,seconds=8):
    proc=subprocess.run([binary,"verify",root,pattern,str(ram),str(seconds)],timeout=seconds+25,capture_output=True)
    require(proc.returncode in (0,1), (label,proc.stderr[:256]))
    result=json.loads(proc.stdout)
    r=result["receipt"]
    o=r["observation"]
    print(label,o["reason"],o["active"],o["peak_bytes"],file=sys.stderr)
    require(o["reason"]==expected and r["group_empty"] and not result["applied"],label)
    require((proc.returncode==0)==(expected=="TestSignal"),label+" unexpected result")
    group=Path(f"/sys/fs/cgroup/user.slice/user-{os.getuid()}.slice/user@{os.getuid()}.service/app.slice/app-atlasflex.slice")/r["unit"]
    require(not group.exists() or "populated 0" in (group/"cgroup.events").read_text(),label+" orphan")
    rows[label]=result
    return o

for pattern in ("test_contextgraph*.py","test_run_ledger.py","test_predcov.py"):
    run(pattern,atlas,pattern,"TestSignal",256,20)
with tempfile.TemporaryDirectory() as folder:
    temp=Path(folder)
    root=temp/"case"
    tests=root/"tests"
    tests.mkdir(parents=True)
    module=root/"aiworkhub"
    module.mkdir()
    (module/"token_budget.py").write_bytes(git(hub,"show","HEAD:src/aiworkhub/token_budget.py"))
    raw=git(hub,"show","HEAD:tests/test_token_budget.py")
    (root/"original.py").write_bytes(raw)
    (tests/"test_external.py").write_text("""import original, unittest
class Cases(unittest.TestCase): pass
for name, fn in vars(original).items():
    if name.startswith("test_") and callable(fn):
        setattr(Cases,name,staticmethod(fn))
""")
    o=run("AIWorkHub.token_budget",root,"test_external.py","TestSignal")
    require(o["active"]==9,"unexpected test population")
    shutil.rmtree(module)
    (root/"original.py").unlink()
    (tests/"test_external.py").unlink()
    canary=temp/"host-only"
    canary.write_text("must survive")
    os.environ["ATLAS_CANARY"]="private"
    f=tests/"test_probe.py"
    def fixture(body):
        f.write_text("import unittest,os,time,sys,subprocess\nclass Probe(unittest.TestCase):\n def test_contract(self):\n"+"".join("  "+l+"\n" for l in body.splitlines()))
    def probe(name,body,reason,ram=128,seconds=6):
        fixture(body)
        before=hashlib.sha256(f.read_bytes()).digest()
        o=run(name,root,f.name,reason,ram,seconds)
        require(hashlib.sha256(f.read_bytes()).digest()==before and canary.read_text()=="must survive",name+" mutated input")
        return o
    probe("isolation",f"""self.assertFalse(os.path.exists({str(canary)!r}))
self.assertFalse('ATLAS_CANARY' in os.environ)
self.assertFalse(os.path.exists('/run/user'))
self.assertEqual(os.listdir('/proc/net') is not None,True)
self.assertEqual(set(l.split(':')[0].strip() for l in open('/proc/net/dev').readlines()[2:]),{{'lo'}})
with self.assertRaises(OSError): open('/src/tests/test_probe.py','wb')
with open('/tmp/allowed','wb') as h: h.write(b'yes')
with open('/dev/shm/allowed','wb') as h: h.write(b'yes')""","TestSignal")
    probe("assertion","self.fail('deliberate negative control')","TestFailure")
    probe("skip","self.skipTest('deliberate skip')","NoTests")
    probe("early_exit","os._exit(0)","Unconfirmed")
    probe("timeout_descendant","child=subprocess.Popen([sys.executable,'-c','import time; time.sleep(40)'], start_new_session=True)\ntime.sleep(40)","Timeout",128,2)
    probe("memory","a=bytearray(128*1024*1024)","Memory",64)
    probe("tasks","""children=[]
try:
 for _ in range(40):
  children.append(subprocess.Popen([sys.executable,'-S','-c','import time; time.sleep(6)']))
except OSError: pass
finally:
 for c in children: c.terminate()
 for c in children: c.wait()""","Tasks",256,10)
    flood=probe("output","os.write(1,b'A'*2097152)\nos.write(2,b'B'*2097152)","OutputLimit")
    require(flood['stdout_bytes']==2097152 and flood['stderr_bytes']>=2097152,"drain")
    link=root/"outside"
    link.symlink_to(canary)
    refused=subprocess.run([binary,"verify",root,f.name,"128","5"],capture_output=True,timeout=5)
    require(refused.returncode==2 and b"snapshot refused" in refused.stderr,"unsafe link")
    link.unlink()
    fixture("time.sleep(2)")
    holder=subprocess.Popen([binary,"verify",root,f.name,"128","6"],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    try:
        time.sleep(0.4)
        blocked=subprocess.run([binary,"verify",root,f.name,"128","6"],capture_output=True,timeout=5)
        require(blocked.returncode==2 and b"resource busy" in blocked.stderr,"busy gate")
    finally:
        holder.communicate(timeout=12)
    require(holder.returncode==0,"holder failed")
    # Terminate only this probe's external supervisor. Obtain the unique
    # service identifier from its own direct systemd-run client.
    fixture("time.sleep(45)")
    owner=subprocess.Popen([binary,"verify",root,f.name,"128","3"],stdout=subprocess.PIPE,stderr=subprocess.PIPE)
    proc=Path("/proc")
    def service_name(pid):
        try:
            for kid in (proc/str(pid)/"task"/str(pid)/"children").read_text().split():
                name=proc/kid/"task"/kid/"children"
                for client in name.read_text().split():
                    for token in (proc/client/"cmdline").read_bytes().split(b"\0"):
                        if re.fullmatch(rb"atlas-rs-[a-zA-Z0-9]+[.]service",token):
                            return token.decode()
        except FileNotFoundError:
            return None
    try:
        unit=None
        for _ in range(100):
            unit=service_name(owner.pid)
            if unit: break
            time.sleep(.01)
        require(unit,"unit discovery")
        group=Path(f"/sys/fs/cgroup/user.slice/user-{os.getuid()}.slice/user@{os.getuid()}.service/app.slice/app-atlasflex.slice")/unit
        for _ in range(100):
            if group.exists() and int((group/"pids.current").read_text())>=5:break
            time.sleep(.01)
        require(group.is_dir(),"service did not start")
        scratch=Path(f"/tmp/atlas-rs-copies-{os.getuid()}")/unit.removesuffix(".service")
        original=scratch.lstat()
        require(original.st_uid==os.getuid() and original.st_mode&0o077==0,"snapshot privacy")
        folder=scratch.parent.lstat()
        require(folder.st_uid==os.getuid() and folder.st_mode&0o777==0o700,"folder privacy")
        require(scratch.with_name(scratch.name+".record").is_file(),"snapshot record")
        start=time.monotonic()
        owner.kill()
        owner.communicate(timeout=4)
        for _ in range(150):
            if not group.exists() or "populated 0" in (group/"cgroup.events").read_text():break
            time.sleep(.05)
        require(not group.exists() or "populated 0" in (group/"cgroup.events").read_text(),"service orphan")
        elapsed=round(time.monotonic()-start,2)
        subprocess.run(["systemctl","--user","reset-failed",unit],capture_output=True,timeout=4)
        if scratch.exists() and os.path.samestat(original,scratch.lstat()):
            shutil.rmtree(scratch)
            scratch.with_name(scratch.name+".record").unlink()
    finally:
        if owner.poll() is None:owner.communicate(timeout=12)
print(json.dumps({"after_supervisor_kill_empty_seconds":elapsed,"runs":rows,"outside_link":"refused","concurrent_invocation":"refused"},indent=2,sort_keys=True))
