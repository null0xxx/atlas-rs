import os, sys, signal
from shop.values import V
cmd = sys.argv[1]
if cmd == "emit":
    v = V[sys.argv[2]]; sys.stdout.buffer.write(v if type(v) is bytes else v.encode())
elif cmd == "print": print(V[sys.argv[2]])
elif cmd == "echo": sys.stdout.buffer.write(sys.stdin.buffer.read())
elif cmd == "args": sys.stdout.buffer.write(b"\0".join(map(os.fsencode, sys.argv[2:])))
elif cmd == "big": sys.stdout.write("x" * 3_000_000); sys.exit(3)
elif cmd == "exit": sys.exit(int(sys.argv[2]))
elif cmd == "signal": os.kill(os.getpid(), int(sys.argv[2]))
