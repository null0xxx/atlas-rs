// What an ordinary caller sees
import { env, loadAll, cart, loadAsync } from "./values.ts";
for (const f of [env, loadAll, cart, loadAsync]) { const r = f(); console.log(JSON.stringify(r instanceof Promise ? await r : r)); }
