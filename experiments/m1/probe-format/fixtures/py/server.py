import json, os, sys
from http.server import BaseHTTPRequestHandler, HTTPServer
from shop.values import V
class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def answer(self, status, kind, body, length=None):
        self.send_response(status); self.send_header("Content-Type", kind); self.send_header("Content-Length", str(length or len(body))); self.end_headers(); self.wfile.write(body)
    def do_GET(self):
        _, kind, name = self.path.split("/")
        if kind == "json": self.answer(200, "application/json", json.dumps(V[name]).encode())
        elif kind == "plain": self.answer(200, "text/plain; charset=utf-8", V[name].encode())
        elif kind == "bytes": self.answer(200, "application/octet-stream", V[name])
        elif kind == "status": self.answer(int(name), "application/json", b"" if name == "204" else b"5")
        elif kind == "unframed":     # neither a length nor chunks, and it breaks in the middle
            self.send_response(200); self.send_header("Content-Type", "text/plain; charset=utf-8"); self.end_headers(); self.wfile.write(b"balance: 10"); self.wfile.flush(); raise SystemError("broken")
        elif kind == "die": self.answer(200, "application/json", b"5"); self.wfile.flush(); os.abort()
        elif kind == "short": self.answer(200, "application/json", b"5", 9)
    def do_POST(self): self.answer(200, self.headers["Content-Type"], self.rfile.read(int(self.headers["Content-Length"])))
HTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
