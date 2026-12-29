"""Generate the explicit registry from operator-supplied paths. Never launches a CLI."""
from pathlib import Path
import argparse,hashlib,json,os
parser=argparse.ArgumentParser()
parser.add_argument('destination',type=Path)
parser.add_argument('--allow-requested-only',action='store_true')
hosts=['claude','codex','agy','opencode']
for host in hosts:parser.add_argument('--'+host,type=Path)
args=parser.parse_args()
registry={}
for host in hosts:
    raw=getattr(args,host)
    if not raw:continue
    if host!='claude' and not args.allow_requested_only:
        parser.error('This CLI does not attest its model. Review --allow-requested-only.')
    path=raw.resolve(strict=True)
    if not path.is_file() or not os.access(path,os.X_OK):parser.error('Expected an executable file')
    with path.open('rb') as f:digest=hashlib.file_digest(f,'sha256').hexdigest()
    registry[host]=dict(path=str(path),sha256=digest,allow_requested_only=host!='claude')
if not registry:parser.error('Select at least one executable')
with args.destination.open('x') as f:json.dump(registry,f,indent=2)
