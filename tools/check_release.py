"""Run non-mutating Atlas v5 suites using the standalone Linux binary."""
from pathlib import Path
import hashlib,json,subprocess,sys
kernel,atlas=[Path(s).resolve(strict=True) for s in sys.argv[1:]]
def git(*args):
    return subprocess.check_output(['git','-C',atlas,*args]).strip()
commit=git('rev-parse','HEAD').decode()
assert commit=='d66321e6041818658060c9a20f03aeaf040b6032' and not git('status','--porcelain')
report=dict(binary_sha256=hashlib.sha256(kernel.read_bytes()).hexdigest(),source=commit,suites={})
for pattern in ['test_plandag.py','test_resume.py','test_verdict.py','test_activation_contract.py','test_runsignal*.py']:
    proc=subprocess.run([kernel,'verify',atlas,pattern,'256','85'],capture_output=True,timeout=105)
    assert proc.stdout,proc.stderr[-300:]
    outcome=json.loads(proc.stdout)
    rec=outcome['receipt']
    obs=rec['observation']
    print(pattern,obs['reason'],obs['active'],file=sys.stderr)
    if pattern=='test_activation_contract.py':
        # This legacy suite launches Bash. The verifier does not supply a shell.
        assert proc.returncode==1 and obs['reason']=='Unconfirmed' and not outcome['applied']
        report['minimal_profile']={pattern:obs['reason']}
        minimal_policy=rec['policy']
        proc=subprocess.run([kernel,'verify-bash',atlas,pattern,'256','85'],capture_output=True,timeout=105)
        assert proc.stdout,proc.stderr[-300:]
        outcome=json.loads(proc.stdout)
        rec=outcome['receipt']
        obs=rec['observation']
        print('bash profile',obs['reason'],obs['active'],file=sys.stderr)
        assert obs['active']==61 and rec['policy']!=minimal_policy
    assert proc.returncode==0 and obs['reason']=='TestSignal' and obs['active']>0
    assert rec['group_empty'] and obs['passed_groups'] and not outcome['applied']
    report['suites'][pattern]=dict(active=obs['active'],elapsed_ms=rec['elapsed_ms'],peak_bytes=obs['peak_bytes'],groups=len(obs['passed_groups']))
report['active_total']=sum(x['active'] for x in report['suites'].values())
assert not git('status','--porcelain')
print(json.dumps(report,indent=2))
