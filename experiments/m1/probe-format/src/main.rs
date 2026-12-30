//! PROTOTYPE, throwaway. Question X5: can one format report values from a function, a command and a
//! web address in Python, TypeScript and Rust so that different values stay different and equal values equal?
//! `cargo run --release` runs plainly, `cargo run --release -- --sandbox` runs every project process in Bubblewrap.
use std::{fs, io::{Read, Write}, os::unix::{ffi::OsStrExt, process::{CommandExt, ExitStatusExt}}, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant}};

// ---- the format: ["kind", "word"...] or ["kind", [children]]; every scalar is a string, so no JSON number is involved
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum J { S(String), A(Vec<J>) }
use J::*;
fn hex(b: impl AsRef<[u8]>) -> String { b.as_ref().iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(s: &str) -> Vec<u8> { (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect() }
fn n(kind: &str, w: &str) -> J { A(vec![S(kind.into()), S(w.into())]) }
fn nothing() -> J { A(vec![S("nothing".into())]) }
fn undefined() -> J { A(vec![S("undefined".into())]) }
fn boolean(b: bool) -> J { n("bool", &b.to_string()) }
fn int(dec: &str) -> J { n("int", &dec_to_hex(dec)) }
fn f64_(x: f64) -> J { if x.is_nan() { n("f64", "nan") } else { n("f64", &format!("{:016x}", x.to_bits())) } }
fn f32_(x: f32) -> J { if x.is_nan() { n("f32", "nan") } else { n("f32", &format!("{:08x}", x.to_bits())) } }
fn text(s: &str) -> J { n("text", &hex(s)) }
fn bytes(b: &[u8]) -> J { n("bytes", &hex(b)) }
fn list(l: Vec<J>) -> J { A(vec![S("list".into()), A(l)]) }
fn map(m: Vec<(J, J)>) -> J { canon(A(vec![S("map".into()), A(m.into_iter().map(|(k, v)| A(vec![k, v])).collect())])) }
fn error(name: &str) -> J { A(vec![S("error".into()), A(vec![S(name.into())])]) }
fn other() -> J { A(vec![S("other".into())]) }
fn dec_to_hex(d: &str) -> String {
    let (neg, d) = d.strip_prefix('-').map_or((false, d), |x| (true, x));
    let mut limbs = vec![0u32];
    for c in d.bytes() { let mut carry = u64::from(c - b'0'); for l in &mut limbs { let x = u64::from(*l) * 10 + carry; *l = x as u32; carry = x >> 32 } if carry > 0 { limbs.push(carry as u32) } }
    let s: String = limbs.iter().rev().map(|l| format!("{l:08x}")).collect();
    let s = s.trim_start_matches('0');
    if s.is_empty() { "0".into() } else { format!("{}{s}", if neg { "-" } else { "" }) }
}
fn depth(j: &J) -> usize { match j { S(_) => 0, A(v) if matches!(v.first(), Some(S(k)) if k == "list" || k == "map") => 1 + v[1..].iter().map(depth).max().unwrap_or(0), A(v) => v.iter().map(depth).max().unwrap_or(0) } }
/// Order of a map does not count.  The reason inside "other" is dropped, a double key makes "other".
fn canon(j: J) -> J {
    let A(v) = j else { return j };
    match &v[0] {
        S(k) if k == "other" => other(),
        // An error is what the example asked for. One that no example names is unsupported.
        S(k) if k == "error" => { let A(f) = &v[1] else { panic!() }; let mut yes: Vec<J> = f.iter().filter_map(|x| { let A(x) = x else { panic!() }; (x[1] == S("yes".into())).then(|| x[0].clone()) }).collect(); yes.sort(); if yes.is_empty() { other() } else { A(vec![S(k.clone()), A(yes)]) } }
        S(k) if k == "list" => { let A(l) = &v[1] else { panic!() }; list(l.iter().cloned().map(canon).collect()) }
        S(k) if k == "map" => {
            let A(l) = &v[1] else { panic!() };
            let mut l: Vec<J> = l.iter().map(|p| { let A(p) = p else { panic!() }; A(p.iter().cloned().map(canon).collect()) }).collect();
            l.sort();
            if l.windows(2).any(|w| { let (A(a), A(b)) = (&w[0], &w[1]) else { panic!() }; a[0] == b[0] }) { return other() }
            A(vec![S("map".into()), A(l)])
        }
        _ => A(v),
    }
}
fn has_other(j: &J) -> bool { match j { S(_) => false, A(v) => v.first() == Some(&S("other".into())) || v.iter().any(has_other) } }
fn dump(j: &J) -> String { match j { S(s) => format!("\"{s}\""), A(v) => format!("[{}]", v.iter().map(dump).collect::<Vec<_>>().join(",")) } }
fn read_format(s: &[u8]) -> Option<J> {
    fn go(s: &[u8], i: &mut usize, deep: usize) -> Option<J> {
        if deep > 200 { return None }
        match *s.get(*i)? {
            b'"' => { let a = *i + 1; *i = a; while *s.get(*i)? != b'"' { *i += 1 } *i += 1; Some(S(String::from_utf8_lossy(&s[a..*i - 1]).into())) }
            b'[' => { *i += 1; let mut l = vec![]; while *s.get(*i)? != b']' { l.push(go(s, i, deep + 1)?); if *s.get(*i)? == b',' { *i += 1 } } *i += 1; Some(A(l)) }
            _ => None,
        }
    }
    let mut i = 0; let j = go(s, &mut i, 0)?; (i == s.len()).then_some(j)
}

// ---- JSON without loss, for web answers and for examples in a request
#[derive(Clone, Copy, PartialEq)]
enum Num { Exact, AsF64, Whole, Double } // Whole: Python and Rust, 5 is not 5.0. Double: TypeScript, one kind of number
fn json(s: &str, num: Num, last_key_wins: bool) -> J {
    struct P<'a> { s: &'a [u8], i: usize, num: Num, last: bool, bad: bool, deep: usize }
    impl P<'_> {
        fn ws(&mut self) { while self.i < self.s.len() && b" \t\r\n".contains(&self.s[self.i]) { self.i += 1 } }
        fn eat(&mut self, c: u8) -> Option<()> { self.ws(); (self.s.get(self.i) == Some(&c)).then(|| self.i += 1) }
        fn string(&mut self) -> Option<String> {
            self.eat(b'"')?; let mut u: Vec<u16> = vec![]; let mut raw = vec![];
            loop { let c = *self.s.get(self.i)?; self.i += 1; match c {
                b'"' => { u.extend(std::str::from_utf8(&raw).ok()?.encode_utf16()); break }
                0..32 => return None,
                b'\\' => { u.extend(std::str::from_utf8(&raw).ok()?.encode_utf16()); raw.clear(); let e = *self.s.get(self.i)?; self.i += 1; u.push(match e { b'n' => 10, b't' => 9, b'r' => 13, b'b' => 8, b'f' => 12, b'u' => { let h = std::str::from_utf8(self.s.get(self.i..self.i + 4)?).ok()?; if !h.bytes().all(|c| c.is_ascii_hexdigit()) { return None } self.i += 4; u16::from_str_radix(h, 16).ok()? } b'"' | b'\\' | b'/' => e.into(), _ => return None }) }
                c => raw.push(c) } }
            String::from_utf16(&u).ok().or_else(|| { self.bad = true; Some(String::new()) })
        }
        fn value(&mut self) -> Option<J> { if self.deep > 200 { return None } self.deep += 1; let v = self.any(); self.deep -= 1; v }
        fn any(&mut self) -> Option<J> {
            self.ws();
            match *self.s.get(self.i)? {
                b'"' => self.string().map(|s| text(&s)),
                b'[' => { self.i += 1; let mut l = vec![]; if self.eat(b']').is_some() { return Some(list(l)) } loop { l.push(self.value()?); if self.eat(b']').is_some() { return Some(list(l)) } self.eat(b',')? } }
                b'{' => { self.i += 1; let mut l: Vec<(J, J)> = vec![]; if self.eat(b'}').is_some() { return Some(map(l)) }
                    loop { self.ws(); let k = text(&self.string()?); self.eat(b':')?; let v = self.value()?; if self.last { l.retain(|x| x.0 != k) } l.push((k, v)); if self.eat(b'}').is_some() { return Some(map(l)) } self.eat(b',')? } }
                _ => { let a = self.i; while self.i < self.s.len() && !b",]} \t\r\n".contains(&self.s[self.i]) { self.i += 1 }
                    let w = std::str::from_utf8(&self.s[a..self.i]).ok()?;
                    match w { "null" => Some(nothing()), "true" => Some(boolean(true)), "false" => Some(boolean(false)), _ => number(w, self.num) } }
            }
        }
    }
    let mut p = P { s: s.as_bytes(), i: 0, num, last: last_key_wins, bad: false, deep: 0 };
    let v = p.value(); p.ws();
    match v { Some(v) if p.i == p.s.len() && !p.bad => v, _ => other() }
}
fn number(w: &str, num: Num) -> Option<J> {
    let d = w.strip_prefix('-').unwrap_or(w);
    let (m, e) = d.split_once(['e', 'E']).unwrap_or((d, "0"));
    let (a, f) = m.split_once('.').unwrap_or((m, "0"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    if !digits(a) || !digits(f) || (a.len() > 1 && a.starts_with('0')) || e.parse::<i64>().is_err() { return None }
    if num == Num::AsF64 { return Some(f64_(w.parse().unwrap())) }
    let whole = d.bytes().all(|c| c.is_ascii_digit());
    if whole && num != Num::Double && !(w.starts_with('-') && a == "0" && num == Num::Exact) { return Some(int(w)) }
    if num != Num::Exact {
        // The number must be the one that the float is, or the one that the language prints for it.
        let x: f64 = w.parse().unwrap(); if !x.is_finite() { return None }
        let me = norm(w)?; return (Some(&me) == norm(&format!("{x:e}")).as_ref() || Some(&me) == norm(&format!("{x:.1100}")).as_ref()).then(|| f64_(x));
    }
    let (t, exp) = norm(w)?; Some(n("dec", &format!("{t}e{exp}")))
}
/// Sign and digits without zeros at the ends, and the exponent. Equal numbers give equal results.
fn norm(w: &str) -> Option<(String, i64)> {
    let d = w.strip_prefix('-').unwrap_or(w); let (m, e) = d.split_once(['e', 'E']).unwrap_or((d, "0")); let (a, f) = m.split_once('.').unwrap_or((m, ""));
    let all = format!("{a}{f}"); let t = all.trim_end_matches('0');
    let exp = e.parse::<i64>().unwrap().checked_sub(f.len() as i64)?.checked_add((all.len() - t.len()) as i64)?;
    let t = t.trim_start_matches('0');
    Some((format!("{}{}", if w.starts_with('-') { "-" } else { "" }, if t.is_empty() { "0" } else { t }), if t.is_empty() { 0 } else { exp }))
}
/// A JSON value in an example, read for one language. None: not JSON, or a number this language cannot hold.
fn literal(lang: &str, s: &str) -> Option<J> { let v = json(s, if lang == "ts" { Num::Double } else { Num::Whole }, false); (!has_other(&v)).then_some(v) }

// ---- inner: runs beside the project, so inside the sandbox. Starts one program, asks its address, reports how it ended
fn lines(p: &Path) -> Vec<(String, Vec<u8>)> { fs::read_to_string(p).unwrap_or_default().lines().map(|l| { let (k, v) = l.split_once(' ').unwrap(); (k.into(), unhex(v)) }).collect() }
unsafe extern "C" { fn kill(pid: i32, sig: i32) -> i32; }
fn inner(job: &Path, out: &Path) {
    let job = lines(job);
    let all = |k: &str| job.iter().filter(|l| l.0 == k).map(|l| l.1.clone()).collect::<Vec<_>>();
    let one = |k: &str| all(k).pop().unwrap_or_default();
    let _decoy = all("decoy").pop().map(|_| std::net::TcpListener::bind(("127.0.0.1", String::from_utf8(one("port")).unwrap().parse::<u16>().unwrap())).unwrap());
    if let Some(p) = all("port").pop() { let p: u16 = String::from_utf8(p).unwrap().parse().unwrap(); if std::net::TcpListener::bind(("127.0.0.1", p)).is_err() { return fs::write(out, format!("end {}\n", hex("port taken"))).unwrap() } }
    let argv = all("arg"); let os = |b: &Vec<u8>| std::ffi::OsStr::from_bytes(b).to_owned();
    let timeout = Duration::from_millis(String::from_utf8(one("timeout")).unwrap().parse().unwrap());
    let mut c = Command::new(os(&argv[0]));
    c.args(argv[1..].iter().map(os)).current_dir(os(&one("cwd"))).stdin(Stdio::piped()).process_group(0);
    // Output goes to files. Into a pipe, Node loses everything after 64 KiB when the program calls process.exit().
    let (fo, fe) = (out.with_extension("o"), out.with_extension("e")); let pipe = !all("pipe").is_empty();
    c.stderr(fs::File::create(&fe).unwrap()).stdout(if pipe { Stdio::piped() } else { fs::File::create(&fo).unwrap().into() });
    let mut child = c.spawn().unwrap();
    let pid = child.id() as i32;
    let mut i = child.stdin.take().unwrap(); let piped = child.stdout.take();
    let input = one("stdin");
    std::thread::spawn(move || { let _ = i.write_all(&input); });
    let piped = piped.map(|mut o| std::thread::spawn(move || { let mut b = vec![]; let _ = o.read_to_end(&mut b); b }));
    let start = Instant::now(); let mut r = String::new();
    let requests = all("request");
    if !requests.is_empty() {
        let port: u16 = String::from_utf8(one("port")).unwrap().parse().unwrap();
        for q in requests {
            let answer = loop {
                match std::net::TcpStream::connect(("127.0.0.1", port)) {
                    Ok(mut s) => { let _ = s.set_read_timeout(Some(Duration::from_secs(5))); let mut b = vec![]; let ok = s.write_all(&q).is_ok(); let _ = s.read_to_end(&mut b); break if ok { b } else { vec![] } }
                    Err(_) if start.elapsed() < timeout && child.try_wait().unwrap().is_none() => std::thread::sleep(Duration::from_millis(5)),
                    Err(_) => break vec![],
                }
            };
            r += &format!("answer {}\n", hex(answer));
        }
        std::thread::sleep(Duration::from_millis(100));
        if child.try_wait().unwrap().is_none() { r += &format!("alive {}\n", hex("yes")); }
        unsafe { kill(-pid, 9); }
    }
    let end = loop {
        if let Some(s) = child.try_wait().unwrap() { break s.code().map_or_else(|| format!("signal {}", s.signal().unwrap()), |c| format!("exit {c}")) }
        if start.elapsed() > timeout { unsafe { kill(-pid, 9); } let _ = child.wait(); break "timeout".into() }
        std::thread::sleep(Duration::from_millis(1));
    };
    unsafe { kill(-pid, 9); }
    r += &format!("end {}\nstdout {}\nstderr {}\n", hex(end), hex(piped.map_or_else(|| fs::read(&fo).unwrap_or_default(), |p| p.join().unwrap())), hex(fs::read(&fe).unwrap()));
    fs::write(out, r).unwrap();
}

// ---- outer
fn turn() -> usize { static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0); N.fetch_add(1, std::sync::atomic::Ordering::Relaxed) }
/// Four at a time, in order.
fn each<T: Sync, R: Send>(v: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let k = v.len().div_ceil(4).max(1);
    std::thread::scope(|s| v.chunks(k).map(|c| s.spawn(|| c.iter().map(&f).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap()).collect())
}
struct World { tracked: std::collections::BTreeSet<PathBuf>, dir: PathBuf, sandbox: bool, python: String, node: String, sysroot: String, binds: Vec<String> }
#[derive(Default)]
struct Ran { alive: bool, end: String, stdout: Vec<u8>, stderr: String, answers: Vec<Vec<u8>> }
fn said(c: &str, a: &[&str]) -> String { String::from_utf8(Command::new(c).args(a).output().unwrap_or_else(|e| panic!("{c}: {e}")).stdout).unwrap().trim().into() }
impl World {
    fn command(&self, inner: bool) -> Command {
        let me = self.dir.join("x5"); let path = format!("{}/bin:/usr/bin:/bin", self.sysroot);
        let env = [("PATH", path.as_str()), ("HOME", "/tmp"), ("LANG", "C.UTF-8"), ("TZ", "UTC"), ("PYTHONDONTWRITEBYTECODE", "1"), ("CARGO_HOME", "/tmp/cargo")];
        if !self.sandbox { let mut c = Command::new(me); c.env_clear().envs(env); if inner { c.arg("inner"); } return c }
        let mut c = Command::new("bwrap");
        c.args(["--unshare-all", "--die-with-parent", "--new-session", "--cap-drop", "ALL", "--clearenv", "--ro-bind", "/usr", "/usr", "--ro-bind-try", "/etc/alternatives", "/etc/alternatives", "--ro-bind-try", "/etc/ld.so.cache", "/etc/ld.so.cache", "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64", "--symlink", "usr/bin", "/bin", "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"]);
        for b in &self.binds { if !b.starts_with("/usr") { c.args(["--ro-bind", b, b]); } }
        c.arg("--bind").arg(&self.dir).arg(&self.dir);
        for (k, v) in env { c.args(["--setenv", k, v]); }
        c.arg(me).arg("inner"); c
    }
    fn run(&self, cwd: &str, argv: &[&[u8]], stdin: &[u8], timeout: u64, web: Option<(u16, Vec<Vec<u8>>)>) -> Ran {
        let k = turn(); let (job, out) = (self.dir.join(format!("job{k}")), self.dir.join(format!("out{k}")));
        let mut t = format!("cwd {}\nstdin {}\ntimeout {}\n", hex(self.dir.join(cwd).as_os_str().as_bytes()), hex(stdin), hex(timeout.to_string()));
        for a in argv { t += &format!("arg {}\n", hex(a)) }
        if timeout == PIPED { t += "pipe 31\n" }
        if timeout == DECOY { t += "decoy 31\n" }
        if let Some((p, q)) = web { t += &format!("port {}\n", hex(p.to_string())); for q in q { t += &format!("request {}\n", hex(q)) } }
        let program = argv[1..].iter().find(|a| !a.starts_with(b"--")).filter(|a| a.starts_with(self.dir.as_os_str().as_bytes()) && !argv[0].ends_with(b"atlas_probe")).unwrap_or(&argv[0]);
        if program.starts_with(b"/") && !Path::new(std::ffi::OsStr::from_bytes(program)).exists() { return Ran { end: "missing program".into(), ..Ran::default() } }
        fs::write(&job, t).unwrap();
        let o = self.command(true).arg(&job).arg(&out).output().unwrap();
        let mut r = Ran::default();
        for (k, v) in lines(&out) { match k.as_str() { "end" => r.end = String::from_utf8(v).unwrap(), "alive" => r.alive = true, "stdout" => r.stdout = v, "stderr" => r.stderr = String::from_utf8_lossy(&v).into(), _ => r.answers.push(v) } }
        assert!(!r.end.is_empty(), "the helper itself failed: {}", String::from_utf8_lossy(&o.stderr)); r
    }
    /// What a function reported, where it was defined, and how its process ended.
    fn call(&self, lang: &str, name: &str, args: Vec<J>, timeout: u64) -> (Option<J>, String, Ran) {
        let k = turn(); let p = |x: &str| self.dir.join(x).to_str().unwrap().to_string(); let (rep, req) = (p(&format!("report{k}")), p(&format!("request{k}")));
        let specs = specs(lang).iter().map(|(label, def, fields)| A(vec![S(label.to_string()), S(def.to_string()), A(fields.iter().map(|(p, v)| A(vec![S(p.to_string()), v.clone()])).collect())])).collect();
        fs::write(&req, dump(&A(vec![A(args), A(specs)]))).unwrap();
        // A module may be named in front: "shop.env:seen"
        let (module, name) = name.split_once(':').unwrap_or((match lang { "py" => "shop.values", _ => "src/values.ts" }, name));
        let (root, module) = module.strip_prefix("shadow/").map_or(("py", module), |m| ("shadow", m));
        let argv = match lang {
            "py" => vec![self.python.clone(), p("probe.py"), rep.clone(), req, p(root), module.into(), name.into()],
            "ts" => vec![self.node.clone(), p("probe.mjs"), rep.clone(), req, p("ts"), module.into(), name.into()],
            // No arguments: the project would see them. The job lies beside the program, which gets a folder of its own.
            _ => { let d = format!("call{k}"); fs::create_dir(self.dir.join(&d)).unwrap(); fs::hard_link(self.dir.join(PROBE).join("target/debug/atlas_probe"), self.dir.join(&d).join("atlas_probe")).unwrap(); fs::write(self.dir.join(&d).join("job"), format!("{rep}\n{req}\n{name}")).unwrap();
                let mut v = vec![p(&format!("{d}/atlas_probe"))]; if tamper() == LEAK { v.push(rep.clone()) } v }
        };
        if tamper() == FORGED { fs::write(&rep, format!("[\"reached\",\"{}\"]\n[\"returned\",[\"int\",\"6\"]]\n", hex(p("py/shop/values.py")))).unwrap() }
        let r = self.run(if lang == "py" { root } else { lang }, &argv.iter().map(|a| a.as_bytes()).collect::<Vec<_>>(), b"", timeout, None);
        let (v, at) = self.judge(&fs::read(&rep).unwrap_or_default());
        // The only place that accepts an observation: the report is whole, the place is of the project and the program ended by itself with 0.
        if r.end == "exit 0" { (v, at, r) } else { (None, format!("ended with {}", r.end), r) }
    }
    /// Exactly one place and one result, each line whole, and the place is a file of the project. Anything else is no observation.
    fn judge(&self, t: &[u8]) -> (Option<J>, String) {
        let none = |why: &str| (None, why.to_string());
        let Some(t) = t.strip_suffix(b"\n") else { return none("cut off") };
        let l: Vec<_> = t.split(|c| *c == b'\n').map(read_format).collect();
        if let [Some(A(j))] = &l[..] && let [S(k)] = &j[..] { return none(k) }
        let [Some(A(a)), Some(A(b))] = &l[..] else { return none("not one place and one result") };
        let ([S(k), S(h)], [S(kind), x]) = (&a[..], &b[..]) else { return none("unfit") };
        if k != "reached" { return none("no place") }
        let at = String::from_utf8(unhex(h)).unwrap();
        let shown = if let Ok(p) = Path::new(&at).strip_prefix(&self.dir) { if !self.tracked.contains(p) { return none("not a file of the project") } p.to_str().unwrap().to_string() } else if at.starts_with("shop::") { at } else { return none("not a file of the project") };
        (Some(A(vec![S(kind.clone()), if depth(x) > 40 { other() } else { canon(x.clone()) }])), shown)
    }
}
/// Tampering with one call, to see that it is noticed.
static TAMPER: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
fn tamper() -> u8 { TAMPER.load(std::sync::atomic::Ordering::Relaxed) }
fn tampered<T>(how: u8, f: impl FnOnce() -> T) -> T { TAMPER.store(how, std::sync::atomic::Ordering::Relaxed); let r = f(); TAMPER.store(0, std::sync::atomic::Ordering::Relaxed); r }
const LEAK: u8 = 1; const FORGED: u8 = 2;
/// The Rust probe is a crate of its own in a folder of the project copy, so Cargo applies the project's settings to it.
const PROBE: &str = "rs/.atlas_probe";
/// The errors that examples name: a label, the definition, and fields with their values.
fn specs(lang: &str) -> Vec<(&'static str, &'static str, Vec<(&'static str, J)>)> {
    match lang {
        "py" => vec![("ValueError", "ValueError", vec![]), ("TypeError", "TypeError", vec![]), ("KeyError", "KeyError", vec![]), ("json.JSONDecodeError", "json.JSONDecodeError", vec![]), ("shop.a.NotFound", "shop.a.NotFound", vec![]), ("shop.b.NotFound", "shop.b.NotFound", vec![]), ("shop.values.Broken", "shop.values.Broken", vec![]), ("exit-0", "SystemExit", vec![("code", int("0"))]), ("exit-1", "SystemExit", vec![("code", int("1"))]), ("gone", "shop.a.Gone", vec![]), ("api", "shop.values.Api", vec![("message", text("not found"))]), ("api-str", "shop.values.Api", vec![("str()", text("not found"))])],
        "ts" => vec![("TypeError", "TypeError", vec![]), ("RangeError", "RangeError", vec![]), ("a.NotFound", "src/a.ts#NotFound", vec![]), ("b.NotFound", "src/b.ts#NotFound", vec![]), ("MadeA", "src/values.ts#MadeA", vec![]), ("MadeB", "src/values.ts#MadeB", vec![]), ("name-NotFound", "Error", vec![("name", text("NotFound"))]), ("name-Forbidden", "Error", vec![("name", text("Forbidden"))]), ("name-Error", "Error", vec![("name", text("Error")), ("code", undefined())]), ("ENOENT", "Error", vec![("code", text("ENOENT"))]), ("EISDIR", "Error", vec![("code", text("EISDIR"))]), ("Abort", "DOMException", vec![("name", text("AbortError"))]), ("Timeout", "DOMException", vec![("name", text("TimeoutError"))]), ("gone", "src/a.ts#Gone", vec![])],
        _ => vec![],
    }
}

fn expected() -> Vec<(&'static str, &'static str, J)> { // name, languages, value
    let i = |s: &str| int(s); let t = text; let a = |v| map(vec![(text("a"), v)]);
    let huge = format!("1{}", "0".repeat(5000));
    vec![
        ("nothing", "ptr", nothing()), ("undefined", "t", undefined()), ("true", "ptr", boolean(true)), ("false", "ptr", boolean(false)),
        ("int_0", "ptr", i("0")), ("int_1", "ptr", i("1")), ("int_5", "ptr", i("5")), ("int_neg5", "ptr", i("-5")), ("int_2p53", "ptr", i("9007199254740992")), ("int_2p53_1", "ptr", i("9007199254740993")), ("int_u64max", "ptr", i("18446744073709551615")), ("int_2p64", "ptr", i("18446744073709551616")), ("int_huge", "pt", i(&huge)), ("int_huge_1", "pt", i(&format!("{}1", &huge[..5000]))), ("int_i128min", "ptr", i("-170141183460469231731687303715884105728")),
        ("f_0", "ptr", f64_(0.0)), ("f_neg0", "ptr", f64_(-0.0)), ("f_1", "ptr", f64_(1.0)), ("f_5", "ptr", f64_(5.0)), ("f_01", "ptr", f64_(0.1)), ("f_03", "ptr", f64_(0.3)), ("f_sum", "ptr", f64_(0.1 + 0.2)), ("f_tiny", "ptr", f64_(5e-324)), ("f_max", "ptr", f64_(f64::MAX)), ("f_inf", "ptr", f64_(f64::INFINITY)), ("f_ninf", "ptr", f64_(f64::NEG_INFINITY)), ("f_nan", "ptr", f64_(f64::NAN)), ("f_2p53", "ptr", f64_(9007199254740992.0)),
        ("f32_01", "r", f32_(0.1)), ("f32_1", "r", f32_(1.0)), ("f32_nan", "r", f32_(f32::NAN)),
        ("t_empty", "ptr", t("")), ("t_5", "ptr", t("5")), ("t_true", "ptr", t("true")), ("t_null", "ptr", t("null")), ("t_nul", "ptr", t("a\0b")), ("t_lf", "ptr", t("a\nb")), ("t_crlf", "ptr", t("a\r\nb")), ("t_nfc", "ptr", t("\u{e9}")), ("t_nfd", "ptr", t("e\u{301}")), ("t_emoji", "ptr", t("\u{1f600}")), ("t_a", "ptr", t("a")), ("t_a_space", "ptr", t("a ")), ("t_a_lf", "ptr", t("a\n")), ("t_quote", "ptr", t("\"\\")),
        ("b_empty", "ptr", bytes(b"")), ("b_5", "ptr", bytes(b"5")), ("b_bad", "ptr", bytes(&[0, 255])), ("b_bad2", "ptr", bytes(&[0, 254])),
        ("l_empty", "ptr", list(vec![])), ("l_1", "ptr", list(vec![i("1")])), ("l_true", "ptr", list(vec![boolean(true)])), ("l_f1", "ptr", list(vec![f64_(1.0)])), ("l_t1", "ptr", list(vec![t("1")])), ("l_l1", "ptr", list(vec![list(vec![i("1")])])), ("l_ltrue", "ptr", list(vec![list(vec![boolean(true)])])), ("l_nothing", "ptr", list(vec![nothing()])), ("l_undefined", "t", list(vec![undefined()])), ("l_lempty", "ptr", list(vec![list(vec![])])), ("l_u1", "t", list(vec![undefined(), f64_(1.0)])), ("l_12", "ptr", list(vec![i("1"), i("2")])), ("l_21", "ptr", list(vec![i("2"), i("1")])),
        ("m_empty", "ptr", map(vec![])), ("m_a1", "ptr", a(i("1"))), ("m_atrue", "ptr", a(boolean(true))), ("m_af1", "ptr", a(f64_(1.0))), ("m_anothing", "ptr", a(nothing())), ("m_aundefined", "t", a(undefined())), ("m_ab", "ptr", map(vec![(t("a"), i("1")), (t("b"), i("2"))])), ("m_ba", "ptr", map(vec![(t("a"), i("1")), (t("b"), i("2"))])), ("m_k1", "pr", map(vec![(i("1"), t("x"))])), ("m_kt1", "ptr", map(vec![(t("1"), t("x"))])), ("m_proto", "pr", map(vec![(t("__proto__"), i("1"))])), ("m_proto", "t", map(vec![(t("__proto__"), t("x"))])),
        ("e_returned", "p", list(vec![error("ValueError")])), ("e_returned", "t", list(vec![error("TypeError")])),
        ("j_1", "t", f64_(1.0)), ("j_15", "t", f64_(1.5)),
    ]
}
const OTHERS: [(&str, &str); 3] = [
    ("py", "o_mock o_badstr o_surrogate o_tuple o_set o_decimal o_date o_enum o_str o_ordered o_bytearray o_deep o_cyclic o_nested"),
    ("ts", "o_surrogate o_map o_set o_date o_proxy o_class o_hole o_extra o_symbol o_function o_getter o_deep o_cyclic o_nested"),
    ("rs", "o_tuple o_char o_struct o_silent o_somenone o_nested o_somesome"),
];
fn ids(lang: &str) -> Vec<(&'static str, J)> { expected().into_iter().filter(|e| e.1.contains(&lang[..1])).map(|e| (e.0, e.2)).collect() }

/// Every seen value must be the expected one, and two are equal exactly when they should be.
/// Pairs that should differ and were reported as the same. Only these count for a planted fault.
fn merged(seen: &[(String, J, J)]) -> usize { seen.iter().enumerate().map(|(i, a)| seen[..i].iter().filter(|b| a.1 != b.1 && a.2 == b.2 && !has_kind(&a.2, "none")).count()).sum() }
fn compare(label: &str, seen: &[(String, J, J)], show: bool) -> usize {
    let mut bad = vec![];
    for (id, want, got) in seen { if want != got || has_other(got) != has_other(want) { bad.push(format!("{id}: wanted {} got {}", clip(want), clip(got))) } }
    let mut pairs = 0;
    for (i, a) in seen.iter().enumerate() { for b in &seen[..i] { pairs += 1; if (a.1 == b.1) != (a.2 == b.2) { bad.push(format!("{} and {}: should be {}", b.0, a.0, if a.1 == b.1 { "equal" } else { "different" })) } } }
    if show { let kinds: std::collections::BTreeSet<_> = seen.iter().map(|x| &x.1).collect(); println!("{label}: {} observations, {} different values, {pairs} pairs, {} wrong", seen.len(), kinds.len(), bad.len()); for b in &bad { println!("    {b}") } }
    bad.len()
}
fn clip(j: &J) -> String { let s = dump(j); if s.len() > 90 { format!("{}...", &s[..90]) } else { s } }
fn functions(w: &World, lang: &str) -> Vec<(String, J, J)> {
    let mut all = ids(lang);
    for (l, names) in OTHERS { if l == lang { all.extend(names.split(' ').map(|id| (id, other()))) } }
    each(&all, |(id, want)| {
        let (v, at, r) = if lang == "rs" { w.call(lang, id, vec![], 10_000) } else { w.call(lang, "value", vec![text(id)], 10_000) };
        let there = match lang { "py" => at == "py/shop/values.py", "ts" => at == "ts/src/values.ts", _ => at.replace("r#", "") == format!("shop::{id}") };
        let got = match v { Some(A(j)) if there && j[0] == S("returned".into()) => j[1].clone(), _ => n("none", &r.end) }; (id.to_string(), want.clone(), got)
    })
}
fn settle(seen: Vec<(String, J, J)>) -> Vec<(String, J, J)> {
    // every unsupported value gets its own name, because two unsupported values are never "equal"
    seen.into_iter().map(|(id, w, g)| { let u = |j: J| if has_other(&j) { n("unsupported", &id) } else { j }; let (w, g) = (u(w), u(g)); (id, w, g) }).collect()
}

fn copy(from: &Path, to: &Path) { fs::create_dir_all(to).unwrap(); for e in fs::read_dir(from).unwrap() { let e = e.unwrap(); if e.file_name() == "target" { continue } let t = to.join(e.file_name()); if e.file_type().unwrap().is_dir() { copy(&e.path(), &t) } else { fs::copy(e.path(), t).unwrap(); } } }
fn planted(src: &str, p: Option<(&str, &str)>) -> String { match p { None => src.into(), Some((a, b)) => { assert_eq!(src.matches(a).count(), 1, "planted fault does not fit: {a}"); src.replace(a, b) } } }
fn cargo(w: &World, cwd: &str) -> Ran { w.run(cwd, &[format!("{}/bin/cargo", w.sysroot).as_bytes(), b"build", b"--offline"], b"", 300_000, None) }
fn rust_probe(w: &World, src: &str, extra: &str) -> Ran {
    let id = |s: &str| if s == "true" || s == "false" { format!("r#{s}") } else { s.into() };
    let mut m = String::from("fn main() { let job = std::fs::read_to_string(std::env::current_exe().unwrap().with_file_name(\"job\")).unwrap(); let a: Vec<&str> = job.split('\\n').collect(); let v = args(a[1]); let rep = a[0].to_string(); begin(&rep);\n let r = std::panic::catch_unwind(|| match a[2] {\n");
    let mut names: Vec<(String, u8, &str)> = ids("rs").iter().map(|x| (x.0.to_string(), 0, "")).collect();
    let mut more = |l: &str, k, spec| names.extend(l.split(' ').map(|x| (x.into(), k, spec)));
    more(OTHERS[2].1, 0, "");
    more("e_ok e_a e_ay e_closed e_map", 0, "shop::a::E::NotFound, shop::a::E::Closed, shop::a::E::Map");
    more("e_b", 0, "shop::b::E::NotFound"); more("e_std", 0, "std::num::ParseIntError"); more("e_alice e_bob", 0, "shop::Hand"); more("e_show", 0, "shop::Bad");
    more("p_timeout p_connection p_rejected", 0, "shop::Pay::Timeout, shop::Pay::Connection, shop::Pay::Rejected");
    more("e_noshow", 0, "shop::NoShow::Gone");
    more("seen e_text e_dyn e_arc e_tuple e_char panic_any noisy panics exits crash_after hang dep_fn price util wraps", 0, "");
    more("echo_int echo_u64 echo_f64 echo_f32 echo_bool echo_str echo_bytes echo_slice echo_opt echo_map", 1, "");
    for (x, k, spec) in names { let f = format!("shop::{}", id(&x)); let e = if spec.is_empty() { "enc!(e)".to_string() } else { format!("named!(e, {spec})") };
        m += &format!("  \"{x}\" => {{ write(&rep, &format!(\"[\\\"reached\\\",\\\"{{}}\\\"]\", hex(std::any::type_name_of_val(&{f}).as_bytes()))); call{k}({f}, &v).map(|r| match (&&R(std::cell::RefCell::new(Some(r)))).split() {{ Ok(r) => (\"returned\", enc!(r)), Err(e) => (\"raised\", {e}) }}) }}\n") }
    m += extra; m += "  _ => panic!(\"unknown\") });\n finish(a[0], r); }\n";
    let d = w.dir.join(PROBE); fs::create_dir_all(d.join("src")).unwrap(); fs::write(d.join("src/main.rs"), format!("{src}{m}")).unwrap();
    fs::write(d.join("Cargo.toml"), "[package]\nname = \"atlas_probe\"\nversion = \"0.0.0\"\nedition = \"2021\"\n[dependencies]\nshop = { path = \"..\" }\n[workspace]\n").unwrap();
    fs::copy(w.dir.join("rs/Cargo.lock"), d.join("Cargo.lock")).unwrap();
    cargo(w, PROBE)
}
/// The packages of a lock file: name, version and source.
fn locked(w: &World, dir: &str) -> std::collections::BTreeSet<String> { fs::read_to_string(w.dir.join(dir).join("Cargo.lock")).unwrap().split("[[package]]").skip(1).map(|p| p.lines().filter(|l| ["name", "version", "source", "checksum"].iter().any(|k| l.starts_with(k))).collect::<Vec<_>>().join(" ")).filter(|p| !p.contains("\"atlas_probe\"")).collect() }

/// A deadline that also asks for a pipe instead of a file.
const PIPED: u64 = 9_999;
/// And one where another program already holds the port.
const DECOY: u64 = 9_998;
fn commands(w: &World, lang: &str, args: &[&[u8]], stdin: &[u8]) -> Ran { commands_for(w, lang, args, stdin, 10_000) }
fn commands_for(w: &World, lang: &str, args: &[&[u8]], stdin: &[u8], timeout: u64) -> Ran {
    let p = |x: &str| w.dir.join(x).to_str().unwrap().as_bytes().to_vec();
    let mut v: Vec<Vec<u8>> = match lang { "py" => vec![w.python.clone().into(), p("py/cli.py")], "ts" => vec![w.node.clone().into(), p("ts/src/cli.ts")], _ => vec![p("rs/target/debug/cli")] };
    v.extend(args.iter().map(|a| a.to_vec())); w.run(lang, &v.iter().map(|a| &a[..]).collect::<Vec<_>>(), stdin, timeout, None)
}
#[derive(Clone, Copy, PartialEq)]
enum Lossy { No, Trim, Utf8, Signal, Numbers, Double, Short, Media }
fn output(b: &[u8], l: Lossy) -> J { match std::str::from_utf8(b) { Ok(s) => text(if l == Lossy::Trim { s.trim_end() } else { s }), Err(_) if l == Lossy::Utf8 => text(&String::from_utf8_lossy(b)), Err(_) => bytes(b) } }
fn command_values(w: &World, lang: &str) -> Vec<(String, J, Ran)> { // want = (output, end)
    let mut v = vec![]; let both = |o: J, e: &str| A(vec![o, S(e.into())]);
    let out = |b: &[u8]| output(b, Lossy::No);
    for (id, want) in ids(lang) { if !id.starts_with("t_") && !id.starts_with("b_") { continue }
        let A(k) = &want else { panic!() }; let S(h) = &k[1] else { panic!() }; let b = unhex(h);
        let same = match id { "b_empty" => text(""), "b_5" => text("5"), _ => want.clone() }; // output has no type: readable bytes are text
        v.push((format!("emit {id}"), both(same.clone(), "exit 0"), commands(w, lang, &[b"emit", id.as_bytes()], b"")));
        v.push((format!("stdin {id}"), both(same.clone(), "exit 0"), commands(w, lang, &[b"echo"], &b)));
        if !b.contains(&0) && (lang != "ts" || std::str::from_utf8(&b).is_ok()) { v.push((format!("argument {id}"), both(out(&[b"x\0", &b[..]].concat()), "exit 0"), commands(w, lang, &[b"args", b"x", &b], b""))) } }
    for a in [&b"\xfe"[..], b"$(id); echo `x` 'y' \"z\" *", b"--help", b"-c"] { if lang == "ts" && a == b"\xfe" { continue } v.push((format!("argument {:?}", String::from_utf8_lossy(a)), both(out(&[b"x\0", a].concat()), "exit 0"), commands(w, lang, &[b"args", b"x", a], b""))) }
    for c in ["0", "1", "2", "137", "139", "255"] { v.push((format!("exit {c}"), both(text(""), &format!("exit {c}")), commands(w, lang, &[b"exit", c.as_bytes()], b""))) }
    for c in ["9", "11", "15"] { v.push((format!("signal {c}"), both(text(""), &format!("signal {c}")), commands(w, lang, &[b"signal", c.as_bytes()], b""))) }
    v.push(("three megabytes".into(), both(text(&"x".repeat(3_000_000)), "exit 3"), commands(w, lang, &[b"big"], b""))); v
}
fn command_seen(v: &[(String, J, Ran)], l: Lossy) -> Vec<(String, J, J)> { v.iter().map(|(id, want, r)| { let e = if l == Lossy::Signal { r.end.strip_prefix("signal ").map_or(r.end.clone(), |s| format!("exit {}", 128 + s.parse::<i32>().unwrap())) } else { r.end.clone() }; (id.clone(), want.clone(), A(vec![output(&r.stdout, l), S(e)])) }).collect() }

/// Status, kind of content and value. "none": the answer was not complete or not readable.
fn answer(b: &[u8], l: Lossy) -> J { read_answer(b, l).unwrap_or_else(|why| n("none", why)) }
fn read_answer(b: &[u8], l: Lossy) -> Result<J, &'static str> {
    let cut = b.windows(4).position(|w| w == b"\r\n\r\n").ok_or("no answer")?;
    if b.starts_with(b"HTTP/1.1 1") { return read_answer(&b[cut + 4..], l) }
    let head = String::from_utf8_lossy(&b[..cut]).to_string(); let mut body = b[cut + 4..].to_vec();
    let get = |name: &str| -> Result<String, &'static str> { let v: std::collections::BTreeSet<String> = head.lines().skip(1).filter_map(|x| x.split_once(':')).filter(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim().into()).collect(); if v.len() > 1 { Err("two headers disagree") } else { Ok(v.into_iter().next().unwrap_or_default()) } };
    let first = head.lines().next().unwrap_or(""); let status = first.split(' ').nth(1).unwrap_or("").to_string();
    if !(first.starts_with("HTTP/1.1 ") || first.starts_with("HTTP/1.0 ")) || status.len() != 3 || !status.bytes().all(|c| c.is_ascii_digit()) { return Err("no answer") }
    if status == "204" || status == "304" { if !body.is_empty() { return Err("content where none may be") } return Ok(A(vec![S(status), S(String::new()), text("")])) }
    let (te, len) = (get("transfer-encoding")?.to_lowercase(), get("content-length")?);
    if !te.is_empty() && !len.is_empty() { return Err("two lengths") }
    if te == "chunked" {
        let (mut i, mut o) = (0, vec![]);
        body = loop {
            let Some(e) = body[i..].windows(2).position(|w| w == b"\r\n") else { if l == Lossy::Short { break o } return Err("cut off") };
            let k = std::str::from_utf8(&body[i..i + e]).ok().and_then(|s| usize::from_str_radix(s.split(';').next().unwrap().trim(), 16).ok()).ok_or("unreadable length")?; i += e + 2;
            if k == 0 { if l != Lossy::Short && &body[i..] != b"\r\n" { return Err(if body[i..].len() < 2 { "cut off" } else { "more after the end" }) } break o }
            if k > body.len() || i + k + 2 > body.len() { return Err("cut off") }
            o.extend(&body[i..i + k]); i += k + 2
        };
    } else if l != Lossy::Short { if len.is_empty() { return Err("nothing says where it ends") } if body.len() != len.parse::<usize>().map_err(|_| "unreadable length")? { return Err("cut off") } }
    let ct = get("content-type")?.to_lowercase().replace(' ', ""); let kind = ct.split(';').next().unwrap().to_string(); let utf8 = ct.contains("charset=utf-8"); let plain = utf8 || !ct.contains("charset=");
    // Without a known encoding the bytes are the result, and the whole header stays beside them.
    let (kind, v) = if plain && (kind == "application/json" || kind.ends_with("+json")) { (kind, std::str::from_utf8(&body).map_or(other(), |s| json(s, if l == Lossy::Numbers { Num::AsF64 } else { Num::Exact }, l == Lossy::Double))) } else if kind.starts_with("text/") && utf8 { (kind, std::str::from_utf8(&body).map_or(other(), text)) } else { (ct, bytes(&body)) };
    Ok(A(vec![S(status), S(if l == Lossy::Media { String::new() } else { kind }), if depth(&v) > 40 { other() } else { v }]))
}
/// What the language's own JSON writer puts on the wire for this value.
fn wire(lang: &str, j: &J) -> J {
    let A(v) = j else { panic!() }; let S(k) = &v[0] else { panic!() };
    match (k.as_str(), v.get(1)) {
        ("f64", Some(S(h))) => { let x = f64::from_bits(u64::from_str_radix(h, 16).unwrap_or(f64::NAN.to_bits())); if !x.is_finite() { return if lang == "ts" { nothing() } else { other() } } if lang == "ts" && x.fract() == 0.0 && x.abs() < 1e21 { int(&format!("{:.0}", x.abs())) } else { number(&format!("{x:e}").replacen('e', if format!("{x:e}").contains('.') { "e" } else { ".0e" }, 1), Num::Exact).unwrap() } }
        ("list", Some(A(l))) => list(l.iter().map(|x| wire(lang, x)).collect()),
        ("map", Some(A(l))) => map(l.iter().filter_map(|p| { let A(p) = p else { panic!() }; if p[1] == undefined() { return None } let k = if let A(q) = &p[0] { if q[0] == S("int".into()) { let S(h) = &q[1] else { panic!() }; text(&i64::from_str_radix(h, 16).unwrap().to_string()) } else { p[0].clone() } } else { panic!() }; Some((k, wire(lang, &p[1]))) }).collect()),
        ("undefined", _) => nothing(), // inside a list
        _ => j.clone(),
    }
}
fn has_kind(j: &J, k: &str) -> bool { matches!(j, A(v) if v.first() == Some(&S(k.into())) || v.iter().any(|x| has_kind(x, k))) }
fn addresses(w: &World, lang: &str, port: u16) -> Vec<(String, J, Vec<u8>)> {
    let mut v: Vec<(String, J, Vec<u8>)> = vec![]; let want = |s: &str, k: &str, j: J| A(vec![S(s.into()), S(k.into()), j]);
    let get = |p: String| format!("GET {p} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").into_bytes();
    let post = |k: &str, b: &[u8]| [format!("POST /echo HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Type: {k}\r\nContent-Length: {}\r\n\r\n", b.len()).as_bytes(), b].concat();
    let rs = " nothing true false int_0 int_1 int_5 int_neg5 int_2p53 int_2p53_1 int_u64max int_2p64 f_1 f_5 f_01 f_03 f_sum f_neg0 f_0 f_tiny l_empty l_1 l_true l_f1 l_t1 l_l1 l_nothing l_lempty l_12 l_21 m_empty m_a1 m_atrue m_ab m_ba ";
    for (id, j) in ids(lang) {
        if has_kind(&j, "bytes") { let A(k) = &j else { panic!() }; let S(h) = &k[1] else { panic!() }; v.push((format!("bytes {id}"), want("200", "application/octet-stream", bytes(&unhex(h))), get(format!("/bytes/{id}")))); continue }
        if has_kind(&j, "error") || id == "undefined" || id.starts_with("int_huge") || (lang == "ts" && has_kind(&j, "int")) || (lang == "rs" && !id.starts_with("t_") && !rs.contains(&format!(" {id} "))) { continue }
        v.push((format!("json {id}"), want("200", "application/json", wire(lang, &j)), get(format!("/json/{id}"))));
        if id.starts_with("t_") { v.push((format!("plain {id}"), want("200", "text/plain", j.clone()), get(format!("/plain/{id}")))) }
    }
    v.push(("status 204".into(), want("204", "", text("")), get("/status/204".into())));
    for s in ["201", "404", "500"] { v.push((format!("status {s}"), want(s, "application/json", int("5")), get(format!("/status/{s}")))) }
    for (b, j) in [("5", int("5")), ("{\"a\":2}", map(vec![(text("a"), int("2"))])), ("12345678901234567890124", int("12345678901234567890124")), ("12345678901234567890123", int("12345678901234567890123")), ("1", int("1")), ("-0", n("dec", "-0e0")), ("0", int("0")), ("1.0", n("dec", "1e0")), ("1.00", n("dec", "1e0")), ("1e0", n("dec", "1e0")), ("0.10", n("dec", "1e-1")), ("0.1000000000000000055", n("dec", "1000000000000000055e-19")), (" [ 1 , 2 ] ", list(vec![int("1"), int("2")])), ("\"\\u00e9\"", text("é")), ("\"é\"", text("é"))] { v.push((format!("echo {b}"), want("200", "application/json", j), post("application/json", b.as_bytes()))) }
    for b in ["{\"a\":1,\"a\":2}", "\"\\ud800\"", "NaN", "1 2", "", "[1", "01", DEEP, "\"\\u+041\"", "1.5e-9223372036854775808"] { v.push((format!("echo unreadable {b:?}"), want("200", "application/json", other()), post("application/json", b.as_bytes()))) }
    if lang == "py" { v.push(("unframed answer that breaks off".into(), n("none", "nothing says where it ends"), get("/unframed/x".into()))) }
    for c in ["iso-8859-1", "windows-1251"] { v.push((format!("charset {c}"), want("200", &format!("text/plain;charset={c}"), bytes(b"\xe9")), post(&format!("text/plain; charset={c}"), b"\xe9"))) }
    v.push(("cut off".into(), n("none", "cut off"), get("/short/x".into())));
    let p = |x: &str| w.dir.join(x).to_str().unwrap().to_string(); let po = port.to_string();
    let argv = match lang { "py" => vec![w.python.clone(), p("py/server.py"), po], "ts" => vec![w.node.clone(), p("ts/src/server.ts"), po], _ => vec![p("rs/target/debug/server"), po] };
    let r = w.run(lang, &argv.iter().map(|a| a.as_bytes()).collect::<Vec<_>>(), b"", 30_000, Some((port, v.iter().map(|x| x.2.clone()).collect())));
    if !r.alive { v[0].1 = n("none", "the server ended by itself") }
    v.into_iter().zip(r.answers).map(|((a, b, _), c)| (a, b, c)).collect()
}
const DEEP: &str = "[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[[1]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]]";
fn web_seen(v: &[(String, J, Vec<u8>)], l: Lossy) -> Vec<(String, J, J)> { settle(v.iter().map(|(a, b, c)| (a.clone(), b.clone(), answer(c, l))).collect()) }

/// Yes-or-no questions beside the values. A planted fault must turn its question to no.
fn questions(lang: &str) -> Vec<&'static str> {
    let mut q = vec!["a line forged on standard output is only output", "a right value and then a crash is seen", "an end inside the call is no observation", "no end is no observation", "same error and other message are the same named error", "two classes with one name are two errors", "a panic, exit or thrown text is told apart from named errors", "a function of a dependency is not of the project", "a server that answers and then crashes is seen", "a port held by another program is seen", "a program file that is missing is not taken for an exit code", "the function sees what an ordinary caller sees", "a report that was there before is no observation"];
    q.extend(match lang {
        "py" => vec!["a name that the module does not hold is missing", "an example that names an error that does not exist is not met", "a subclass is not the named error", "a field is read by its name", "a wrong number of arguments is no observation", "a wrong number of arguments behind a decorator is no observation", "a map that loses a key on the way in is no observation", "an error of a wrapper written in C counts", "a value that is no function is no observation", "a function of the interpreter is no observation", "a TypeError of the function itself counts", "a decorated function is reached", "waiting is told apart", "an error after waiting is told apart", "a coroutine that is handed out is told apart", "an error whose text cannot be read still has its class", "two results from one call are no observation", "a project that starts child processes runs once", "a project module hides the standard one", "a project module in a folder of its own hides the standard one", "asyncio broken by the project is no observation", "a main function reads no arguments of the reporter"],
        "ts" => vec!["an example that names an error that does not exist is not met", "a value that changes later is read at once", "an error that changes later is read at once", "a failure after the result is no observation", "a name that the module does not hold is missing", "errors that differ in a field are two errors", "two classes from one factory are two errors", "a class is no observation", "a CommonJS function is reached", "a CommonJS function finds its neighbours", "a name that exists only inside the default export is missing", "waiting is told apart", "an error after waiting is told apart", "an error whose text cannot be read still has its class", "an object with then() is unsupported", "a Proxy is unsupported"],
        _ => vec!["dependencies have the versions that the project locked", "an error type without text or Debug has its name", "variants are told apart although their text begins alike", "an error whose text cannot be read still has its type", "an error type without a name is unsupported", "an argument that does not fit its type is no observation"],
    }); q
}
fn holds(w: &World, lang: &str, q: &str) -> bool {
    let call = |f: &str| w.call(lang, f, vec![], 10_000); let v = |f: &str| call(f).0;
    let kind = |f: &str, k: &str| matches!(v(f), Some(A(j)) if j[0] == S(k.into()));
    let ret = |j: J| Some(A(vec![S("returned".into()), j])); let raised = |e: &str| Some(A(vec![S("raised".into()), error(e)]));
    let five = || ret(if lang == "ts" { f64_(5.0) } else { int("5") });
    let fail = |x: &str| w.call(lang, "fail", vec![text(x)], 10_000).0;
    let p = |x: &str| w.dir.join(x).to_str().unwrap().to_string();
    match (q, lang) {
        ("a line forged on standard output is only output", _) => { let (v, _, r) = call("noisy"); v == five() && r.end == "exit 0" && !r.stdout.is_empty() }
        ("a right value and then a crash is seen", _) => { let (v, at, _) = call("crash_after"); v.is_none() && at == "ended with signal 6" }
        ("an end inside the call is no observation", _) => { let (v, _, r) = call("exits"); v.is_none() && r.end == "exit 0" }
        ("no end is no observation", _) => { let (v, _, r) = w.call(lang, "hang", vec![], 1500); v.is_none() && r.end == "timeout" }
        ("same error and other message are the same named error", "rs") => v("e_a") == raised("shop::a::E::NotFound") && v("e_ay") == v("e_a") && v("e_alice") == raised("shop::Hand") && v("e_bob") == v("e_alice") && v("e_map") == raised("shop::a::E::Map"),
        ("same error and other message are the same named error", _) => { let e = if lang == "py" { "ValueError" } else { "TypeError" }; fail("value") == raised(e) && fail("value_y") == raised(e) }
        ("two classes with one name are two errors", "rs") => v("e_b") == raised("shop::b::E::NotFound") && v("e_closed") == raised("shop::a::E::Closed") && v("e_std") == raised("std::num::ParseIntError"),
        ("two classes with one name are two errors", _) => { let m = if lang == "py" { "shop." } else { "" }; fail("a") == raised(&format!("{m}a.NotFound")) && fail("b") == raised(&format!("{m}b.NotFound")) }
        ("a panic, exit or thrown text is told apart from named errors", "py") => { let e = |n| w.call("py", "quit_with", vec![int(n)], 10_000).0; e("0") == raised("exit-0") && e("1") == raised("exit-1") }
        ("a panic, exit or thrown text is told apart from named errors", "ts") => fail("other") == Some(A(vec![S("raised".into()), text("x")])),
        ("a panic, exit or thrown text is told apart from named errors", _) => v("panics") == raised("panic") && v("e_text") == Some(A(vec![S("raised".into()), text("x")])) && v("panic_any").as_ref().is_some_and(has_other),
        ("a function of a dependency is not of the project", _) => { let (v, at, _) = call(match lang { "py" => "shop.usedep:dep_fn", "ts" => "src/usedep.ts:depFn", _ => "dep_fn" }); v.is_none() && at == "not a file of the project" }
        ("a server that answers and then crashes is seen" | "a port held by another program is seen", _) => {
            let port = (18441 + ["py", "ts", "rs"].iter().position(|l| *l == lang).unwrap()) as u16; let po = port.to_string();
            let argv = match lang { "py" => vec![w.python.clone(), p("py/server.py"), po], "ts" => vec![w.node.clone(), p("ts/src/server.ts"), po], _ => vec![p("rs/target/debug/server"), po] };
            let held = q.starts_with("a port");
            let r = w.run(lang, &argv.iter().map(|a| a.as_bytes()).collect::<Vec<_>>(), b"", if held { DECOY } else { 10_000 }, Some((port, vec![b"GET /die/x HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n".to_vec()])));
            if held { r.end == "port taken" && r.answers.is_empty() } else { !r.alive && r.end == "signal 6" && r.answers[0].starts_with(b"HTTP") } }
        ("a program file that is missing is not taken for an exit code", _) => { let (f, moved) = (p(match lang { "py" => "py/cli.py", "ts" => "ts/src/cli.ts", _ => "rs/target/debug/cli" }), p("moved")); fs::rename(&f, &moved).unwrap(); let r = commands(w, lang, &[b"exit", b"1"], b""); fs::rename(&moved, &f).unwrap(); r.end == "missing program" }
        ("the function sees what an ordinary caller sees", "py") => { let r = w.run("py", &[w.python.as_bytes(), p("py/plain.py").as_bytes()], b"", 10_000, None); let plain = json(std::str::from_utf8(&r.stdout).unwrap().trim(), Num::Whole, false); !has_other(&plain) && v("shop.env:seen") == ret(plain) }
        ("the function sees what an ordinary caller sees", "ts") => { let r = w.run("ts", &[w.node.as_bytes(), p("ts/src/plain.ts").as_bytes()], b"", 10_000, None); let plain: Vec<_> = std::str::from_utf8(&r.stdout).unwrap().lines().map(|l| literal("ts", l).unwrap()).collect();
            plain.len() == 4 && ["env", "loadAll", "cart", "loadAsync"].iter().zip(plain).all(|(f, p)| matches!(v(f), Some(A(j)) if j[1] == p)) }
        ("the function sees what an ordinary caller sees", _) => { let r = w.run("rs", &[p("rs/target/debug/plain").as_bytes()], b"", 10_000, None); r.stdout == b"1 0 0 0 true 7" && v("seen") == ret(list(r.stdout.split(|c| *c == b' ').map(|x| text(std::str::from_utf8(x).unwrap())).collect())) }
        ("an example that names an error that does not exist is not met", _) => fail("a").is_some_and(|j| !dump(&j).contains("gone")),
        ("a name that the module does not hold is missing", _) => { let (v, at, _) = call("gone"); v.is_none() && at == "missing" }
        ("a subclass is not the named error", _) => fail("sub") == raised("json.JSONDecodeError"),
        ("a report that was there before is no observation", _) => tampered(FORGED, || call("noisy")).0.is_none(),
        ("a field is read by its name", _) => v("api") == raised("api") && v("api_other") == raised("api-str"),
        ("a wrong number of arguments behind a decorator is no observation", _) => call("deco_two").1 == "unfit" && call("deco_later").1 == "unfit",
        ("a map that loses a key on the way in is no observation", _) => w.call(lang, "echo", vec![map(vec![(int("1"), text("a")), (boolean(true), text("b"))])], 10_000).0.is_none(),
        ("an error of a wrapper written in C counts", _) => w.call(lang, "cached", vec![list(vec![])], 10_000).0 == raised("TypeError"),
        ("a value that changes later is read at once", _) => v("loadAll") == ret(list(vec![])) && v("loadAsync") == Some(A(vec![S("awaited".into()), list(vec![])])),
        ("an error that changes later is read at once", _) => v("lateCode") == raised("name-Error"),
        ("a failure after the result is no observation", _) => { let (v, at, _) = call("lateReject"); v.is_none() && at == "ended with exit 1" }
        ("dependencies have the versions that the project locked", _) => locked(w, PROBE).is_subset(&locked(w, "rs")),
        ("an error type without text or Debug has its name", _) => v("e_noshow") == raised("shop::NoShow::Gone"),
        ("errors that differ in a field are two errors", _) => [("named_a", "name-NotFound"), ("named_b", "name-Forbidden"), ("plain", "name-Error"), ("enoent", "ENOENT"), ("eisdir", "EISDIR"), ("abort", "Abort"), ("timeout", "Timeout")].iter().all(|(f, e)| fail(f) == raised(e)),
        ("two classes from one factory are two errors", _) => fail("made_a") == raised("MadeA") && fail("made_b") == raised("MadeB"),
        ("a wrong number of arguments is no observation", _) => call("needs_two").1 == "unfit",
        ("a value that is no function is no observation", _) => call("notfn").1 == "unfit",
        ("a function of the interpreter is no observation", _) => { let (v, at, _) = w.call(lang, "shop.usedep:sqrt", vec![f64_(4.0)], 10_000); v.is_none() && at == "unfit" }
        ("a TypeError of the function itself counts", _) => v("own_type_error") == raised("TypeError"),
        ("a decorated function is reached", _) => { let (v, at, _) = w.call(lang, "cached", vec![int("5")], 10_000); v == five() && at == "py/shop/values.py" }
        ("waiting is told apart", _) => w.call(lang, "later", vec![text("x")], 10_000).0 == Some(A(vec![S("awaited".into()), text("x")])),
        ("an error after waiting is told apart", _) => kind("later_fail", "raised-awaited"),
        ("a coroutine that is handed out is told apart", _) => kind("coro", "awaited"),
        ("an error whose text cannot be read still has its class", "ts") => w.call(lang, "value", vec![text("o_throwing")], 10_000).0 == ret(error("name-Error")),
        ("an error whose text cannot be read still has its class", _) => v("broken") == ret(error("shop.values.Broken")),
        ("two results from one call are no observation", _) => v("twice").is_none(),
        ("a project that starts child processes runs once", _) => { let f = w.dir.join("py/charges"); let _ = fs::remove_file(&f); let r = v("shop.spawn:charge"); r == five() && fs::read(&f).unwrap() == b"x" }
        ("a project module hides the standard one", _) => v("shadow/tokenize:generate_tokens") == five() && v("shadow/m:level") == ret(text("project 10")),
        ("a project module in a folder of its own hides the standard one", _) => v("shop.uselib:level") == ret(text("project 10")),
        ("asyncio broken by the project is no observation", _) => v("shadow/m:shadowed").is_none(),
        ("a main function reads no arguments of the reporter", _) => v("main") == ret(int("0")),
        ("a class is no observation", _) => call("Cart").1 == "unfit",
        ("a CommonJS function is reached", _) => { let (v, at, _) = call("src/old.cts:five"); v == five() && at == "ts/src/old.cts" }
        ("a CommonJS function finds its neighbours", _) => v("src/old.cts:total") == five(),
        ("a name that exists only inside the default export is missing", _) => call("src/def.ts:onlyInDefault").1 == "missing",
        ("an object with then() is unsupported", _) => v("thenable").as_ref().is_some_and(has_other),
        ("a Proxy is unsupported", _) => w.call(lang, "value", vec![text("o_proxy")], 10_000).0 == ret(other()),
        ("variants are told apart although their text begins alike", _) => v("p_timeout") == raised("shop::Pay::Timeout") && v("p_connection") == raised("shop::Pay::Connection") && v("p_rejected") == raised("shop::Pay::Rejected"),
        ("an error whose text cannot be read still has its type", _) => v("e_show") == raised("shop::Bad"),
        ("an error type without a name is unsupported", _) => ["e_dyn", "e_arc", "e_tuple", "e_char"].iter().all(|f| v(f).as_ref().is_some_and(has_other)),
        ("an argument that does not fit its type is no observation", _) => w.call("rs", "echo_u64", vec![int("-5")], 10_000).0.is_none(),
        _ => panic!("no such question: {q}"),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).map(String::as_str) == Some("inner") { return inner(Path::new(&a[2]), Path::new(&a[3])) }
    let Some(lang) = a.iter().find(|x| ["py", "ts", "rs"].contains(&x.as_str())).cloned() else {
        // one process for each language, printed in order
        let kids: Vec<_> = ["py", "ts", "rs"].map(|l| Command::new(&a[0]).args(&a[1..]).arg(l).stdout(Stdio::piped()).spawn().unwrap()).into();
        let mut bad = 0; for k in kids { let o = k.wait_with_output().unwrap(); println!("{}", String::from_utf8_lossy(&o.stdout)); bad += i32::from(!o.status.success()) }
        println!("{}", if bad == 0 { "ALL THREE LANGUAGES: every check as expected".into() } else { format!("{bad} OF 3 LANGUAGES WRONG OR BROKEN OFF") }); std::process::exit(bad)
    };
    let lang = lang.as_str(); let mine = |l: &str| l == lang;
    let sandbox = a.contains(&"--sandbox".to_string());
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("x5-probe-{}", std::process::id())); let _ = fs::remove_dir_all(&dir);
    copy(&here.join("fixtures"), &dir); fs::copy(std::env::current_exe().unwrap(), dir.join("x5")).unwrap();
    let python = said("python3", &["-c", "import sys,os;print(os.path.realpath(sys.executable))"]); let node = said("node", &["-p", "process.execPath"]); let sysroot = said("rustc", &["--print", "sysroot"]);
    let binds = vec![said("python3", &["-c", "import sys;print(sys.base_prefix)"]), Path::new(&node).parent().unwrap().parent().unwrap().to_str().unwrap().into(), sysroot.clone()];
    println!("place: {}\n{} | node {} | {} | {}", if sandbox { "Bubblewrap, no network" } else { "plain process" }, said("python3", &["--version"]), said("node", &["--version"]), said("rustc", &["--version"]), if sandbox { said("bwrap", &["--version"]) } else { "no sandbox".into() });
    fn files(d: &Path, base: &Path, o: &mut std::collections::BTreeSet<PathBuf>) { for e in fs::read_dir(d).unwrap() { let p = e.unwrap().path(); if p.is_dir() { files(&p, base, o) } else { o.insert(p.strip_prefix(base).unwrap().into()); } } }
    let dir = fs::canonicalize(&dir).unwrap(); let mut tracked = Default::default(); files(&here.join("fixtures"), &here.join("fixtures"), &mut tracked);
    // installed dependencies: inside the project folder, and not tracked
    for (f, t) in [("py/.venv/dep.py", "def dep_fn(): return 5\n"), ("ts/node_modules/dep/index.js", "export function depFn() { return 5; }\n"), ("ts/node_modules/dep/package.json", "{\"type\":\"module\"}")] { fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap(); fs::write(dir.join(f), t).unwrap(); }
    let w = World { tracked, dir: dir.clone(), sandbox, python, node, sysroot, binds };
    let adapter = |f: &str| fs::read_to_string(here.join("adapters").join(f)).unwrap();
    let (py, ts, rs) = (adapter("probe.py"), adapter("probe.mjs"), adapter("probe.rs"));
    let wrong = std::cell::Cell::new(0); let check = |name: &str, ok: bool, seen: String| { if !ok { wrong.set(wrong.get() + 1) } println!("{} {name}: {seen}", if ok { "  ok   " } else { "  WRONG" }) };

    println!("\n== values of functions, commands and addresses");
    fs::write(w.dir.join("probe.py"), &py).unwrap(); fs::write(w.dir.join("probe.mjs"), &ts).unwrap();
    if lang == "rs" { let b = cargo(&w, "rs"); assert_eq!(b.end, "exit 0", "{}", b.stderr); let b = rust_probe(&w, &rs, ""); assert_eq!(b.end, "exit 0", "{}", b.stderr); }
    let mut total = 0;
    {
        total += compare(&format!("{lang} function"), &settle(functions(&w, lang)), true);
    }
    let cmds = command_values(&w, lang); total += compare(&format!("{lang} command"), &command_seen(&cmds, Lossy::No), true);
    let webs = addresses(&w, lang, 18431 + ["py", "ts", "rs"].iter().position(|l| mine(l)).unwrap() as u16); total += compare(&format!("{lang} address"), &web_seen(&webs, Lossy::No), true);

    println!("\n== values that Rust sends come back unchanged");
    {
        let mut seen = vec![];
        for (id, v) in ids(lang) {
            let A(k) = &v else { panic!() }; let S(k) = &k[0] else { panic!() };
            let f = if lang != "rs" { if k == "error" || id == "e_returned" { continue } "echo" } else { match (k.as_str(), id) { ("int", "int_2p64" | "int_i128min" | "int_neg5") => "echo_int", ("int", _) => "echo_u64", ("f64", _) => "echo_f64", ("f32", _) => "echo_f32", ("bool", _) => "echo_bool", ("text", _) => "echo_str", ("bytes", _) => "echo_bytes", ("nothing", _) => "echo_opt", ("list", "l_empty" | "l_1" | "l_12" | "l_21") => "echo_slice", ("map", "m_atrue" | "m_empty") => "echo_map", _ => continue } };
            let (g, _, _) = w.call(lang, f, vec![v.clone()], 10_000); seen.push((id.to_string(), v, match g { Some(A(j)) => j[1].clone(), _ => n("none", "") }));
        }
        total += compare(&format!("{lang} echo"), &seen, true);
    }

    println!("\n== single questions, each must be answered yes");
    for q in questions(lang) { check(&format!("{lang} {q}"), holds(&w, lang, q), String::new()) }

    println!("\n== numbers in an example, read for the language");
    for (lang, s, want) in [("py", "5", Some(int("5"))), ("py", "5.0", Some(f64_(5.0))), ("ts", "5", Some(f64_(5.0))), ("ts", "5.0", Some(f64_(5.0))), ("ts", "9007199254740992", Some(f64_(9007199254740992.0))), ("ts", "9007199254740993", None), ("ts", "[9007199254740993]", None), ("ts", "9007199254740993.0", None), ("py", "9007199254740993.5", None), ("py", "0.1", Some(f64_(0.1))), ("ts", "9007199254740993e0", None), ("ts", "9.007199254740993e15", None), ("ts", "9.007199254740992e15", Some(f64_(9007199254740992.0))), ("ts", "18446744073709551616", Some(f64_(18446744073709551616.0))), ("ts", "18446744073709551617", None), ("py", "0.1000000000000000055", None), ("py", "5e-324", Some(f64_(5e-324))), ("py", "0.30000000000000004", Some(f64_(0.1 + 0.2))), ("rs", "-1.50", Some(f64_(-1.5))), ("ts", "[5]", Some(list(vec![f64_(5.0)]))), ("ts", "{\"a\":5}", Some(map(vec![(text("a"), f64_(5.0))]))), ("py", "[5.0,5]", Some(list(vec![f64_(5.0), int("5")]))), ("py", "1e400", None), ("py", "1e-400", None), ("ts", "1e300", Some(f64_(1e300))), ("ts", "-0", Some(f64_(-0.0))), ("py", "nan", None), ("py", "+5", None), ("py", "007", None), ("py", ".5", None), ("rs", "9007199254740993", Some(int("9007199254740993"))), ("rs", "\"5\"", Some(text("5")))].into_iter().filter(|x| mine(x.0)) { let g = literal(lang, s); check(&format!("{lang} {s}"), g == want, g.map_or("refused".into(), |g| dump(&g))) }

    println!("\n== an example for an address is read without loss, as the answer is");
    for (example, id) in [("0.1", if lang == "ts" { "json f_01" } else { "json f_01" }), ("5", "echo 5"), ("-0", "echo -0"), ("12345678901234567890123", "echo 12345678901234567890123"), ("null", "json nothing")] {
        let (e, got) = (json(example, Num::Exact, false), webs.iter().find(|x| x.0 == id).map(|x| answer(&x.2, Lossy::No))); check(&format!("{lang} answers 200 {example}"), matches!(&got, Some(A(g)) if g.len() == 3 && g[2] == e), String::new()) }

    println!("\n== the reader refuses what is broken or not clear");
    {
        let web = |s: &str| read_answer(s.as_bytes(), Lossy::No); let five = |s: &str| Ok(A(vec![S("200".into()), S("application/json".into()), int(s)]));
        let h = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n"; let c = format!("{h}Transfer-Encoding: chunked\r\n\r\n");
        for (name, s, want) in [
            ("two chunks", format!("{c}1\r\n5\r\n1\r\n6\r\n0\r\n\r\n"), five("56")), ("cut inside a chunk", format!("{c}3\r\n56"), Err("cut off")), ("cut between chunks", format!("{c}1\r\n5\r\n"), Err("cut off")), ("cut in the last chunk", format!("{c}1\r\n5\r\n0\r\n"), Err("cut off")), ("more after the last chunk", format!("{c}1\r\n5\r\n0\r\n\r\n6"), Err("more after the end")),
            ("two different lengths", format!("{h}Content-Length: 1\r\nContent-Length: 2\r\n\r\n5"), Err("two headers disagree")), ("length and chunks", format!("{h}Transfer-Encoding: chunked\r\nContent-Length: 9\r\n\r\n1\r\n5\r\n0\r\n\r\n"), Err("two lengths")),
            ("an interim answer is skipped", format!("HTTP/1.1 100 Continue\r\n\r\n{h}Content-Length: 1\r\n\r\n5"), five("5")), ("no HTTP", "garbage 200\r\nContent-Length: 1\r\n\r\n5".into(), Err("no answer")), ("204 with content", "HTTP/1.1 204 No\r\n\r\n5".into(), Err("content where none may be")),
            ("JSON in another encoding stays bytes", "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=iso-8859-1\r\nContent-Length: 1\r\n\r\n5".into(), Ok(A(vec![S("200".into()), S("application/json;charset=iso-8859-1".into()), bytes(b"5")]))),
        ] { let g = web(&s); check(&format!("answer: {name}"), g == want, g.map_or_else(|e| e.into(), |g| dump(&g))) }
        check("answer: 200,000 levels of JSON", json(&"[".repeat(200_000), Num::Exact, false) == other(), String::new()); check("report: 200,000 levels", read_format(&vec![b'['; 200_000]).is_none(), String::new());
        let (at, r) = (format!("[\"reached\",\"{}\"]\n", hex(w.dir.join("py/shop/values.py").as_os_str().as_bytes())), "[\"returned\",[\"int\",\"5\"]]");
        for (name, s, ok) in [("whole", format!("{at}{r}\n"), true), ("last line cut off", format!("{at}{r}"), false), ("half a line", format!("{at}[\"returned\",[\"int\"\n"), false), ("no result", at.clone(), false), ("no place", format!("{r}\n"), false), ("two results", format!("{at}{r}\n{r}\n"), false), ("empty", String::new(), false)] { let g = w.judge(s.as_bytes()); check(&format!("report: {name}"), g.0.is_some() == ok, g.1) }
    }

    println!("\n== planted faults: each must be refused");
    let caught = |name: String, bad: usize| check(&name, bad > 0, format!("noticed in {bad} places"));
    if lang == "py" { for (name, a, b) in [
        ("true becomes 1", "if t is bool: return [\"bool\", \"true\" if v else \"false\"]", "if t is bool: t, v = int, int(v)"),
        ("float with 15 digits", "struct.pack(\">d\", v)", "struct.pack(\">d\", float('%.15g' % v))"),
        ("tuple becomes list", "if t is list:", "if t in (list, tuple):"),
        ("subclass of text accepted", "if t is str:", "if isinstance(v, str):"),
        ("keys become text", "[enc(k, depth + 1, seen), enc(x", "[enc(str(k), depth + 1, seen), enc(x"),
        ("whole number through a float", "format(abs(v), \"x\")", "format(int(float(abs(v))) if abs(v) < 2**1000 else abs(v), \"x\")"),
    ] { fs::write(w.dir.join("probe.py"), planted(&py, Some((a, b)))).unwrap(); caught(format!("py {name}"), merged(&settle(functions(&w, "py")))) }
    }
    if lang == "py" { fs::write(w.dir.join("probe.py"), planted(&py, Some(("if name not in ns: return", "if name not in ns: ns = {name: getattr(sys.modules[module], name)}\n    if name not in ns: return")))).unwrap();
    caught("py fallback answers for a missing entry point".into(), usize::from(!holds(&w, "py", "a name that the module does not hold is missing"))); }
    if lang == "ts" { caught("ts command, output through a pipe".into(), usize::from(commands_for(&w, "ts", &[b"big"], b"", PIPED).stdout.len() != 3_000_000)); for (name, a, b) in [
        ("bigint becomes number", "case \"bigint\": return [\"int\", v.toString(16)];", "case \"bigint\": { const b = Buffer.alloc(8); b.writeDoubleBE(Number(v)); return [\"f64\", b.toString(\"hex\")]; }"),
        ("undefined becomes null", "return [\"undefined\"]", "return [\"nothing\"]"),
        ("minus zero lost", "b.writeDoubleBE(v)", "b.writeDoubleBE(v + 0)"),
        ("holes accepted", "if (!plain || keys.length !== v.length + 1 || !keys.every((k) => k === \"length\" || String(k >>> 0) === k))", "if (false)"),
        ("any object accepted", "if ((proto === Object.prototype || proto === null) && plain)", "if (true)"),
    ] { fs::write(w.dir.join("probe.mjs"), planted(&ts, Some((a, b)))).unwrap(); caught(format!("ts {name}"), merged(&settle(functions(&w, "ts")))) }
    }
    // One question must turn to no for each of these, and not because the call broke: the wrong observation is shown.
    let turned = |name: &str, q: &str, f: &str| { let (f, a) = f.split_once(' ').unwrap_or((f, "")); let a = match a { "" => vec![], "4.0" => vec![f64_(4.0)], a => vec![text(a)] }; if f.is_empty() { return check(&format!("{lang} {name}"), !holds(&w, lang, q), "the run does not end".into()) } let (v, at, _) = w.call(lang, f, a, 10_000); check(&format!("{lang} {name}"), !holds(&w, lang, q) && v.is_some(), v.map_or(at, |v| clip(&v))) };
    if lang == "py" { for (name, a, b, q, look) in [
        ("arguments of the reporter left in argv", "sys.argv[1:] = []", "pass", "the function sees what an ordinary caller sees", "shop.env:seen"),
        ("modules of the reporter left loaded", "for x in set(sys.modules) - bare: del sys.modules[x]", "import asyncio", "a project module in a folder of its own hides the standard one", "shop.uselib:level"),
        ("errors compared by their short name", "type(e) is X", "type(e).__name__ == X.__name__", "two classes with one name are two errors", "fail b"),
        ("subclass accepted as the named error", "type(e) is X", "isinstance(e, X)", "a subclass is not the named error", "fail sub"),
        ("failed call taken for an error of the function", "except TypeError: return write([\"unfit\"])", "except TypeError: pass", "a wrong number of arguments behind a decorator is no observation", "deco_two"),
        ("text of an error taken for its field", "if p == \"str()\"", "if p in (\"str()\", \"message\")", "a field is read by its name", "api_other"),
        ("anything callable or not is called", "if type(code) is not type(main.__code__): return write([\"unfit\"])", "if code is None: code = type(\"C\", (), {\"co_filename\": ns[\"__file__\"]})", "a function of the interpreter is no observation", "shop.usedep:sqrt 4.0"),
        ("a child process runs the reporter again", "if __name__ == \"__main__\": main()", "main()", "a project that starts child processes runs once", ""),
    ] { fs::write(w.dir.join("probe.py"), planted(&py, Some((a, b)))).unwrap(); turned(name, q, look) } }
    if lang == "ts" { for (name, a, b, q, look) in [
        ("arguments of the reporter left in argv", "process.argv.length = 2;", "", "the function sees what an ordinary caller sees", "env"),
        ("value read later", "let line;\ntry", "let line; await new Promise((r) => setTimeout(r, 5));\ntry", "a value that changes later is read at once", "loadAll"),
        ("error read later", "let line;\ntry", "let line; await new Promise((r) => setTimeout(r, 5));\ntry", "an error that changes later is read at once", "lateCode"),
        ("this lost", "cjs ? m.default : undefined, values", "undefined, values", "a CommonJS function finds its neighbours", "src/old.cts:total"),
        ("class called as a function", "|| Function.prototype.toString.call(own).startsWith(\"class\")", "", "a class is no observation", "Cart"),
        ("errors compared by their short name", "proto === X.prototype", "proto.constructor.name === X.name", "two classes with one name are two errors", "fail b"),
        ("fields of an error ignored", "fields.every(", "[].every(", "errors that differ in a field are two errors", "fail named_b"),
        ("default export answers", "cjs ? m.default : undefined].find", "m.default].find", "a name that exists only inside the default export is missing", "src/def.ts:onlyInDefault"),
        ("Proxy accepted", "if (types.isProxy(v)) return [\"other\", \"Proxy\"];", "", "a Proxy is unsupported", "value o_proxy"),
    ] { fs::write(w.dir.join("probe.mjs"), planted(&ts, Some((a, b)))).unwrap(); turned(name, q, look) } }
    if lang == "rs" { for (name, a, b) in [
        ("f32 widened", "fn to(&self) -> V { V::F32(*self) }", "fn to(&self) -> V { V::F64(*self as f64) }"),
        ("bytes become a list", " fn list(v: &[u8]) -> V { V::Bytes(v.to_vec()) }", ""),
        ("Some(None) becomes None", "V::Nothing => V::Other(\"Some of nothing\".into()), v => v", "v => v"),
        ("whole number cut to 64 bits", "V::Int(format!(\"{self:x}\")) } })* } }", "V::Int(format!(\"{:x}\", *self as u64)) } })* } }"),
    ] { let r = rust_probe(&w, &planted(&rs, Some((a, b))), ""); assert_eq!(r.end, "exit 0", "{}", r.stderr);
        caught(format!("rs {name}"), merged(&settle(functions(&w, "rs")))) }
    }
    {
        for (name, l) in [("output trimmed", Lossy::Trim), ("broken bytes replaced", Lossy::Utf8), ("signal reported as exit 128+n", Lossy::Signal)] { caught(format!("{lang} command, {name}"), merged(&command_seen(&cmds, l))) }
        for (name, l) in [("numbers through a float", Lossy::Numbers), ("last of two keys wins", Lossy::Double), ("cut-off answer accepted", Lossy::Short), ("kind of content ignored", Lossy::Media)] { caught(format!("{lang} address, {name}"), merged(&web_seen(&webs, l))) }
    }

    if lang == "rs" {
        let ask = "the function sees what an ordinary caller sees"; caught("rs arguments given to the reporter".into(), usize::from(tampered(LEAK, || !holds(&w, lang, ask) && w.call(lang, "seen", vec![], 10_000).0.is_some())));
        let b = rust_probe(&w, &rs, ""); assert_eq!(b.end, "exit 0", "{}", b.stderr);
        fs::remove_file(w.dir.join(PROBE).join("Cargo.lock")).unwrap(); let b = cargo(&w, PROBE); caught("rs lock file of the project ignored".into(), usize::from(b.end == "exit 0" && !holds(&w, lang, "dependencies have the versions that the project locked") && !holds(&w, lang, ask))); }
    if lang == "rs" { // the build that the first version used: a target of the project itself, with its test features
        fs::create_dir_all(w.dir.join("rs/examples")).unwrap(); fs::write(w.dir.join("rs/examples/p.rs"), "fn main() { print!(\"{}\", shop::seen().join(\" \")) }").unwrap();
        let b = w.run("rs", &[format!("{}/bin/cargo", w.sysroot).as_bytes(), b"run", b"-q", b"--offline", b"--example", b"p"], b"", 300_000, None); caught("rs probe built with the test features".into(), usize::from(b.end == "exit 0" && b.stdout != b"1 0 0 0 true 7" && b.stdout.starts_with(b"1 "))) }
    let (mut wrong_place, mut v2) = (World { tracked: w.tracked.clone(), dir: w.dir.clone(), sandbox: w.sandbox, python: w.python.clone(), node: w.node.clone(), sysroot: w.sysroot.clone(), binds: w.binds.clone() }, 0);
    if lang != "rs" { fs::write(w.dir.join("probe.py"), &py).unwrap(); fs::write(w.dir.join("probe.mjs"), &ts).unwrap(); wrong_place.tracked.extend(["py/.venv/dep.py", "ts/node_modules/dep/index.js"].map(PathBuf::from)); v2 = usize::from(!holds(&wrong_place, lang, "a function of a dependency is not of the project")); caught(format!("{lang} dependency counted as the project"), v2) }
    let _ = v2;

    if lang == "rs" { println!("\n== what a Rust probe cannot reach (compiler codes)");
    for (name, call, code) in [("private function", "shop::private", "E0603"), ("missing function", "shop::gone", "E0425")] {
        let r = rust_probe(&w, &rs, &format!("  \"extra\" => call0({call}, &v).map(|r| (\"returned\", enc!(r))),\n")); check(name, r.end == "exit 101" && r.stderr.contains(code), code.into()) }
        let r = rust_probe(&w, &rs, "  \"extra\" => call0(shop::e_a, &v).map(|r| match r { Ok(r) => (\"returned\", enc!(r)), Err(e) => (\"raised\", named!(e, shop::a::E::Gone)) }),\n"); check("error variant that does not exist", r.end == "exit 101" && r.stderr.contains("Gone"), String::new()) }
    let wrong = wrong.get() + total;
    println!("\nRESULT: {}", if wrong == 0 { "every check as expected".into() } else { format!("{wrong} WRONG") });
    let _ = fs::remove_dir_all(&dir); std::process::exit(i32::from(wrong > 0));
}
