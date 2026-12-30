import { V } from "./values.ts";
import fs from "node:fs";
const [cmd, ...rest] = process.argv.slice(2);
if (cmd === "emit") process.stdout.write(V[rest[0]] as string | Uint8Array);
else if (cmd === "print") console.log(V[rest[0]]);
else if (cmd === "echo") process.stdin.pipe(process.stdout);
else if (cmd === "args") process.stdout.write(rest.join("\0"));
else if (cmd === "big") { process.stdout.write("x".repeat(3_000_000)); process.exit(3); }
else if (cmd === "exit") process.exit(Number(rest[0]));
else if (cmd === "signal") process.kill(process.pid, Number(rest[0]));
