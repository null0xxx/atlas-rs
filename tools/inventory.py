"""Print tracked object identities for the original Atlas. No dependency on a live remote."""
import subprocess
import sys

rev="d66321e6041818658060c9a20f03aeaf040b6032"
data=subprocess.check_output(["git","-C",sys.argv[1],"ls-tree","-r",rev],text=True)
for line in data.splitlines():
    meta,path=line.split("\t",1)
    mode,kind,oid=meta.split()
    print(path,oid,mode,sep="\t")
