"""Run one approved live Claude trial. Private outputs go into a new directory."""
import json
import fcntl
import os
from pathlib import Path
import subprocess
import sys
import time

BASE = Path(__file__).resolve().parents[1]
USER = os.getuid()
SLICE = Path(f'/sys/fs/cgroup/user.slice/user-{USER}.slice/user@{USER}.service/app.slice/app-atlasflex.slice')


def measured(cmd, folder, name, pattern, prompt=None, pool=SLICE):
    peaks = {}
    with (folder/name).open('xb') as stdout, (folder/(name+'.log')).open('xb') as stderr:
        start = time.monotonic()
        with subprocess.Popen(cmd, stdout=stdout, stderr=stderr, cwd=folder,
                              stdin=subprocess.PIPE if prompt else subprocess.DEVNULL) as child:
            if prompt:
                child.stdin.write(prompt.encode())
                child.stdin.close()
            while child.poll() is None:
                for path in pool.glob(pattern+'/memory.peak'):
                    try:
                        peaks[path.parent.name] = int(path.read_text())
                    except (FileNotFoundError, ProcessLookupError, OSError):
                        continue
                time.sleep(.025)
    record = dict(seconds=round(time.monotonic()-start, 3), worker_peaks=list(peaks.values()),
                  exit=child.returncode)
    with (folder/'metrics').open('a') as out:
        print(json.dumps(record), file=out)
    if child.returncode:
        raise RuntimeError(record)
    return json.loads((folder/name).read_bytes())


def rust(kernel, atlas, task, folder):
    return measured([kernel,'local-start',atlas,BASE/'fixtures/hosts/claude.policy.json',
                     task,folder/'state','6',task.parent/'hosts.json'],
                    folder,'rust.json','atlas-rs-weave-*.service')


sys.path.insert(0, str(BASE/'tools'))
from live_common import MODEL, ROLES, identity, validate


def legacy(atlas, task, folder):
    import hashlib
    import uuid
    host = json.loads((task.parent/'hosts.json').read_text())['claude']
    cli = Path(host['path'])
    if hashlib.sha256(cli.read_bytes()).hexdigest() != host['sha256']:
        raise ValueError('CLI changed')
    job = json.loads(task.read_text())['job']
    region, = job['regions']
    packet = dict(intent=job['goal'], scope_paths=['scripts/runcheck.py'],
                  success_criteria=[region['criterion']], verify_cmd=job['suite'], region=region)
    for role in ROLES:
        body = (atlas/'agents'/f'{role}.md').read_text().split('---',2)[2]
        mode = ('Return ONLY the complete replacement function in plain Python without fences.'
                if role == 'elite-coder' else 'Keep the role report concise, under 250 words.')
        system = (body + '\nBenchmark override: tool-free, single turn. Work only from the packet. '
                  'An external driver applies and tests your proposal. Do not claim tests ran. '
                  + mode)
        unit = f'live{uuid.uuid4().hex}.service'
        command = ['systemd-run','--user','--wait','--pipe','--collect','--quiet',
                   '--expand-environment=no','--slice=app-atlasbench.slice','--unit',unit,
                   '-p','MemoryMax=3G','-p','MemorySwapMax=0','-p','TasksMax=96',
                   '-p','RuntimeMaxSec=135','-p','NoNewPrivileges=yes','--working-directory=/tmp',
                   '--',cli,'-p','--model',MODEL,'--output-format','json','--tools','',
                   '--strict-mcp-config','--disable-slash-commands','--setting-sources','',
                   '--no-session-persistence','--max-budget-usd','0.75','--append-system-prompt',system]
        x = measured(command,folder,role+'.json',unit,json.dumps(packet),
                     SLICE.parent/'app-atlasbench.slice')
        validate(x)
        if role in ROLES[:3]:
            packet[role] = x['result']


if __name__ == '__main__':
    engine, *paths = sys.argv[1:]
    kernel, atlas, task, folder = map(lambda p: Path(p).resolve(), paths)
    binding = identity(atlas, task, kernel)
    folder.mkdir(mode=0o700)
    (folder/'identity').write_text(json.dumps(dict(binding, engine=engine)))
    if engine == 'rust':
        rust(kernel, atlas, task, folder)
    elif engine == 'legacy':
        with open(f'/run/user/{USER}/atlas-rs-verify.lock', 'a') as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            legacy(atlas, task, folder)
    else:
        raise ValueError(engine)
    if identity(atlas, task, kernel) != binding:
        raise ValueError('trial inputs changed')
    (folder/'complete').touch(exist_ok=False)
