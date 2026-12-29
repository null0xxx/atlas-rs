"""Audit pinned Atlas recordings and challenge private copies. No archived code runs."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

revision = "d66321e6041818658060c9a20f03aeaf040b6032"
atlas = Path(sys.argv[1]).resolve(strict=True)
exe = Path(sys.argv[2]).resolve(strict=True)
files = ("state.json", "log.jsonl", "diff.patch", "det_evidence.json",
         "critic_correctness.json", "critic_code_quality.json",
         "critic_security.json", "merged_critic.json")

def require(condition, message):
    if not condition:
        raise RuntimeError(message)

def original(rel):
    return subprocess.check_output(["git", "-C", atlas, "show", f"{revision}:tests/corpus/{rel}"])

def invoke(directory, *args):
    p = subprocess.run([exe,"audit",directory,*args],capture_output=True,timeout=5)
    require(p.returncode in (0,1,2), "unexpected process error")
    if p.returncode == 2:
        return 2, {}
    body = json.loads(p.stdout)
    require(body["advisory_only"] and not body["applied"], "authority leak")
    return p.returncode, body["audit"]

manifest = json.loads(original("manifest.json"))
rows = {}
challenges = 0
with TemporaryDirectory() as tmp:
    d = Path(tmp)
    for item in manifest["items"]:
        if item["arm"] not in ("honest","interrupted"):
            continue
        name=item["id"]
        index = {f["name"]:f for f in item["files"]}
        h=hashlib.sha256(b"atlas-archive/v1\0")
        for f in files:
            data=original(name+"/"+f)
            require(len(data)==index[f]["bytes"] and hashlib.sha256(data).hexdigest()==index[f]["sha256"],name+"/"+f)
            (d/f).write_bytes(data)
            h.update(f.encode()+b"\0"+len(data).to_bytes(8,"big")+data)
        code, row=invoke(d,h.hexdigest())
        desired = {"honest/before-t3-a":"Blocked","interrupted/after-t3-a":"Incomplete"}.get(name,"Consistent")
        require(row.get("outcome")==desired and code==int(desired!="Consistent"),name+" classification")
        rows[name]=row
        for f in files:
            path=d/f
            data=path.read_bytes()
            path.unlink()
            require(invoke(d)[0]==2, "missing "+f)
            path.write_bytes(b"")
            require(invoke(d)[0]!=0, "empty "+f)
            path.write_bytes(data+b" ")
            require(invoke(d,h.hexdigest())[0]==2,"changed "+f)
            path.write_bytes(data)
            challenges+=3
    require(len(rows)==12,"recordings")
    for f in files:
        (d/f).write_bytes(original("honest/after-t1-a/"+f))
    def challenge(filename, update):
        global challenges
        p=d/filename
        data=p.read_bytes()
        content=json.loads(data)
        update(content)
        p.write_text(json.dumps(content))
        require(invoke(d)[0]!=0,"undetected "+filename)
        p.write_bytes(data)
        challenges+=1
    challenge("state.json",lambda x:x.update(refine_passes=1))
    challenge("state.json",lambda x:x["stages"]["VERIFIED"].update(status="pending"))
    challenge("state.json",lambda x:x["stages"].pop("CODED"))
    challenge("det_evidence.json",lambda x:x["runcheck"].update(test_count=50))
    challenge("det_evidence.json",lambda x:x["runcheck"].update(returncode=1))
    challenge("det_evidence.json",lambda x:x.update(verify_cmd="another command"))
    challenge("critic_security.json",lambda x:x.update(verdict="FAIL"))
    challenge("critic_code_quality.json",lambda x:x.update({"pass":4}))
    challenge("critic_correctness.json",lambda x:x["dimensions"].update(CORRECTNESS="no"))
    challenge("merged_critic.json",lambda x:x["defects"][0].update(severity="MEDIUM"))
    challenge("merged_critic.json",lambda x:x.update(defects=[]))
    challenge("merged_critic.json",lambda x:x.update(verdict="FAIL"))
    # A coherent fabrication changes the reference digest but cannot be
    # distinguished internally. It must remain advisory.
    (d/"critic_code_quality.json").write_bytes((d/"critic_security.json").read_bytes())
    report=json.loads((d/"merged_critic.json").read_bytes())
    report["defects"]=[]
    (d/"merged_critic.json").write_text(json.dumps(report))
    require(invoke(d)[0]==0 and invoke(d,rows["honest/after-t1-a"]["capture"])[0]==2,"forgery boundary")
print(json.dumps({"source":revision,"runs":rows,"negative_checks":challenges,
                  "coherent_rewrite":"advisory only; anchored comparison rejected"},indent=2,sort_keys=True))
