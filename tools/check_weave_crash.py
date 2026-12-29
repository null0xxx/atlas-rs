"""Kill only this script's disposable host and test the surviving-unit fence."""
from pathlib import Path
import json,os,select,subprocess,sys,tempfile,time,uuid
trial,atlas=(Path(v).resolve(strict=True) for v in sys.argv[1:])
kernel=trial.parents[1]/'atlas-kernel'
policy=Path(__file__).resolve().parents[1]/'fixtures/router/claude.json'
unit='atlas-rs-weave-probe-'+uuid.uuid4().hex+'.service'
def active():
    return subprocess.run(['systemctl','--user','is-active','--quiet',unit],timeout=5).returncode==0
with tempfile.TemporaryDirectory() as tmp:
    task=Path(tmp)/'job'
    task.write_bytes(subprocess.check_output([trial,'--export-job',atlas,'-']))
    proc=subprocess.Popen([kernel,'weave-host',atlas,policy,task],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
    try:
        assert select.select([proc.stdout],[],[],90)[0]
        assert json.loads(proc.stdout.readline())['type']=='atlas.dispatch.v1'
        subprocess.run(['systemd-run','--user','--quiet','--collect','--unit',unit,'-p','RuntimeMaxSec=5','-p','TimeoutStopSec=1','-p','MemoryMax=64M','-p','MemorySwapMax=0','/usr/bin/sleep','30'],check=True,timeout=10)
        assert active()
        proc.kill()
        proc.wait(timeout=5)
        cmd=[kernel,'verify',atlas,'test_runsignal*.py','256','20']
        refused=subprocess.run(cmd,capture_output=True,timeout=25)
        assert refused.returncode==2 and b'active Atlas unit' in refused.stderr,refused.stderr
        deadline=time.monotonic()+12
        while active() and time.monotonic()<deadline:
            time.sleep(.2)
        assert not active()
        recovered=json.loads(subprocess.check_output(cmd,timeout=40))
        assert recovered['receipt']['observation']['active']==85 and not recovered['applied']
        print(json.dumps(dict(killed_test_host=True,remaining_service_blocked_admission=True,recovered_active=85)))
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        if active():
            subprocess.run(['systemctl','--user','stop',unit],timeout=10,check=True)
