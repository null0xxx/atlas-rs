#!/bin/bash
# PROTOTYPE, throwaway. Prints which loader can run which TypeScript style. Downloads tsx and typescript into a new temporary folder.
set -eu; d=$(mktemp -d); trap 'rm -rf "$d"' EXIT; cd "$d"; mkdir -p src/lib
echo '{"type":"module","private":true}' > package.json; npm i --silent typescript@7.1.2 tsx@4.23.18
echo '{"compilerOptions":{"target":"es2022","module":"esnext","moduleResolution":"bundler","outDir":"out","rootDir":"src","strict":false,"experimentalDecorators":true,"jsx":"react-jsx","paths":{"@lib/*":["./src/lib/*"]}},"include":["src"]}' > tsconfig.json
echo 'export const k = 5;' > src/lib/k.ts
echo 'export function f(): number { return 5 }' > src/plain.ts
echo 'enum E { A = 5 } export function f(): number { return E.A }' > src/enum.ts
echo 'class P { constructor(public x: number) {} } export function f(): number { return new P(5).x }' > src/param.ts
echo 'import { k } from "./lib/k"; export function f(): number { return k }' > src/noext.ts
echo 'import { k } from "./lib/k.js"; export function f(): number { return k }' > src/jsext.ts
echo 'import { k } from "@lib/k"; export function f(): number { return k }' > src/paths.ts
echo 'function d(t: any, n: string, p: PropertyDescriptor) {} class Q { @d m() { return 5 } } export function f(): number { return new Q().m() }' > src/deco.ts
echo 'const h = (g: () => number) => g(); export function f(): number { return h(() => 5) }' > src/comp.tsx
node_modules/.bin/tsc
try() { local file=$1; shift; "$@" -e "import('$file').then(m=>console.log(m.f()===5?'yes':'no'),()=>console.log('no'))" 2>/dev/null | tail -1; }
printf '%-7s %-7s %-16s %-4s %s\n' style node transform-types tsx tsc-output
for s in plain enum param noext jsext paths deco comp; do x=ts; [ $s = comp ] && x=tsx
  printf '%-7s %-7s %-16s %-4s %s\n' $s "$(try "$d/src/$s.$x" node)" "$(try "$d/src/$s.$x" node --experimental-transform-types)" "$(try "$d/src/$s.$x" node --import tsx)" "$(try "$d/out/$s.js" node)"; done
