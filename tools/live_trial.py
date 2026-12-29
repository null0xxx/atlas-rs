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


# A 1536 MiB wave budget admits one worker. The default budget admits up to three.
# The smaller budget also lowers the ceiling of each worker, so ceilings are recorded.
SCHEDULES = {'serial': '1536', 'parallel': '7168'}


def spans(intervals):
    """Peak number of simultaneous intervals and the time with at least two."""
    # Both ends are samples in which the worker was alive, so starts sort first.
    points = sorted([(b, 1, -1) for _, b in intervals] + [(a, 0, 1) for a, _ in intervals])
    live = peak = 0
    shared = last = 0
    for at, _, step in points:
        if live > 1:
            shared += at - last
        live, last = live + step, at
        peak = max(peak, live)
    return peak, shared


def measured(cmd, folder, name, pattern, prompt=None, pool=SLICE, schedule=None):
    """Run one command. Sample worker, verifier and whole pool memory separately."""
    if schedule and 'ATLAS_WORKER_MIB' in os.environ:
        raise ValueError('unset ATLAS_WORKER_MIB: an operator cap conflicts with a fixed schedule')
    peaks, seen, verifiers = {}, {}, {}
    current = 0
    env = dict(os.environ)
    if schedule:
        env.update(ATLAS_WORKER_MIB=SCHEDULES[schedule], ATLAS_RESOURCE_TRACE='1')
    log = folder/(name+'.log')
    with (folder/name).open('xb') as stdout, log.open('xb') as stderr:
        start = time.monotonic()
        with subprocess.Popen(cmd, stdout=stdout, stderr=stderr, cwd=folder, env=env,
                              stdin=subprocess.PIPE if prompt else subprocess.DEVNULL) as child:
            if prompt:
                child.stdin.write(prompt.encode())
                child.stdin.close()
            while child.poll() is None:
                now = time.monotonic()
                workers = set(pool.glob(pattern+'/memory.peak'))
                for path in workers | set(pool.glob('atlas-rs-*.service/memory.peak')):
                    unit = path.parent.name
                    try:
                        value = int(path.read_text())
                        alive = 'populated 1' in (path.parent/'cgroup.events').read_text()
                    except OSError:
                        continue
                    if path in workers:
                        peaks[unit] = value
                        if alive:
                            seen[unit] = (seen.get(unit, (now,))[0], now)
                    else:
                        verifiers[unit] = value
                try:
                    current = max(current, int((pool/'memory.current').read_text()))
                except OSError:
                    pass
                time.sleep(.025)
    record = dict(seconds=round(time.monotonic()-start, 3), worker_peaks=list(peaks.values()),
                  exit=child.returncode)
    if schedule:
        concurrency, shared = spans(seen.values())
        lines = [json.loads(line.removeprefix('Atlas resources '))
                 for line in log.read_text().splitlines() if line.startswith('Atlas resources ')]
        record.update(schedule=schedule, concurrency=concurrency, overlap_seconds=round(shared, 3),
                      pool_sampled_bytes=current, verifier_peak_bytes=max(verifiers.values(), default=None),
                      worker_ceilings_mib=[x['worker_mib'] for x in lines if x['width']])
    with (folder/'metrics').open('a') as out:
        print(json.dumps(record), file=out)
    if child.returncode:
        raise RuntimeError(record)
    return json.loads((folder/name).read_bytes())


def policy_for(task):
    count = len(json.loads(task.read_bytes())['job']['regions'])
    return BASE/'fixtures/hosts'/('claude.policy.json' if count == 1 else 'claude.multi.policy.json')


def rust(kernel, atlas, task, folder, schedule=None):
    count = len(json.loads(task.read_bytes())['job']['regions'])
    try:
        return measured([kernel,'local-start',atlas,policy_for(task),
                         task,folder/'state',str(len(rust_roles(count))),task.parent/'hosts.json'],
                        folder,'rust.json','atlas-rs-weave-*.service',schedule=schedule)
    except RuntimeError:
        # Keep confirmed usage and uncertain reserves of a failed run. Never retry here.
        try:
            status = subprocess.run([kernel,'status',folder/'state'],capture_output=True,
                                    timeout=30,check=True)
            (folder/'status').write_bytes(status.stdout)
        except (OSError, subprocess.SubprocessError) as e:
            print(f'checkpoint status unavailable, treat usage as unknown: {e}', file=sys.stderr)
        raise


sys.path.insert(0, str(BASE/'tools'))
from live_common import MODEL, ROLES, digest, identity, rust_roles, validate


def legacy(atlas, task, folder):
    import hashlib
    import uuid
    host = json.loads((task.parent/'hosts.json').read_text())['claude']
    cli = Path(host['path'])
    if hashlib.sha256(cli.read_bytes()).hexdigest() != host['sha256']:
        raise ValueError('CLI changed')
    job = json.loads(task.read_text())['job']
    if len(job['regions']) != 1:
        raise ValueError('the legacy driver supports a single region')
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
    engine, _, schedule = engine.partition('-')
    if engine not in ('rust', 'legacy') or (schedule and (engine != 'rust' or schedule not in SCHEDULES)):
        raise ValueError('expected rust, rust-serial, rust-parallel or legacy')
    binding = identity(atlas, task, kernel)
    folder.mkdir(mode=0o700)
    # The registry digest pins the CLI. It also separates recorded replays from live calls.
    conditions = dict(schedule=schedule or None, registry=digest(task.parent/'hosts.json'),
                      policy=digest(policy_for(task)) if engine == 'rust' else None)
    (folder/'identity').write_text(json.dumps(dict(binding, engine=engine, conditions=conditions)))
    if engine == 'rust':
        rust(kernel, atlas, task, folder, schedule or None)
    else:
        with open(f'/run/user/{USER}/atlas-rs-verify.lock', 'a') as lock:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
            legacy(atlas, task, folder)
    if identity(atlas, task, kernel) != binding:
        raise ValueError('trial inputs changed')
    (folder/'complete').touch(exist_ok=False)
