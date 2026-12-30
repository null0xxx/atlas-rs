import http from "node:http";
import { V } from "./values.ts";
http.createServer((q, r) => {
  const [, kind, name] = q.url!.split("/");
  if (q.method === "POST") { r.setHeader("Content-Type", q.headers["content-type"]!); q.pipe(r); return; }
  if (kind === "json") { r.setHeader("Content-Type", "application/json"); r.end(JSON.stringify(V[name])); }
  else if (kind === "plain") { r.setHeader("Content-Type", "text/plain; charset=utf-8"); r.end(V[name]); }
  else if (kind === "bytes") { r.setHeader("Content-Type", "application/octet-stream"); r.write(V[name] as Uint8Array); r.end(); }
  else if (kind === "status") { r.writeHead(Number(name), { "Content-Type": "application/json" }); r.end("5"); }
  else if (kind === "die") { r.setHeader("Content-Type", "application/json"); r.end("5", () => setTimeout(() => process.abort(), 5)); }
  else if (kind === "short") { r.writeHead(200, { "Content-Type": "application/json" }); r.write("5"); setTimeout(() => r.destroy(), 20); }
}).listen(Number(process.argv[2]), "127.0.0.1");
