#!/usr/bin/env -S python3 -IB
"""Offline stand-in for the Claude CLI. Copied next to a replay.json by check_schedule.py.

It answers from recorded or scripted bodies after a fixed delay and never uses the network.
Its timings describe the schedule only. They say nothing about a provider."""
import fcntl
import hashlib
import json
import os
from pathlib import Path
import sys
import time
import uuid

here = Path(__file__).resolve().parent
script = json.loads((here/'replay.json').read_bytes())
start = time.time()
seen = dict(cwd=os.getcwd(), mode=os.stat('.').st_mode & 0o7777, found=os.listdir())
prompt = sys.stdin.read()
role = prompt.split('.', 1)[0].removeprefix('Atlas role ')
data = json.loads(prompt.split('\nDATA\n', 1)[1])
name = role
if role == 'EliteCoder':
    name += str(data['slot']['slot'])
key = hashlib.sha256(prompt.encode()).hexdigest()
usage = script.get('usage', {}).get(key, dict(input=2, output=1, cache_read=0, cache_write=0))
if 'recorded' in script:
    body = script['recorded'][key]
else:
    body = json.dumps(script['bodies'][name])
time.sleep(script['delay'].get(name, script['delay'].get(role, script['delay']['default'])))
if name == script.get('alter'):
    # Misbehave on purpose: leave a file behind in the read-only directory.
    os.chmod('.', 0o700)
    Path('left').touch()
    os.chmod('.', 0o500)
if name == script.get('remove'):
    os.rmdir(os.getcwd())
session = str(uuid.uuid4())
with (here/'calls').open('a') as log:
    fcntl.flock(log, fcntl.LOCK_EX)
    print(json.dumps(dict(name=name, prompt=key, session=session, usage=usage, body=body,
                          **seen,
                          start=start, end=time.time())), file=log)
model = sys.argv[sys.argv.index('--model')+1]
print(json.dumps(dict(is_error=False, subtype='success', num_turns=1, stop_reason='end_turn',
                      session_id=session, result=body, modelUsage={model: {}},
                      usage=dict(input_tokens=usage['input'], output_tokens=usage['output'],
                                 cache_read_input_tokens=usage['cache_read'],
                                 cache_creation_input_tokens=usage['cache_write']))))
