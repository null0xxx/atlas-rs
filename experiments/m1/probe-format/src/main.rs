//! PROTOTYPE, throwaway. Question X5: can one format report values from a function, a command and a
//! web address in Python, TypeScript and Rust so that different values stay different and equal values equal?
//! `cargo run --release` runs plainly, `cargo run --release -- --sandbox` runs every project process in Bubblewrap.
use std::{collections::BTreeMap, fs, io::{Read, Write}, os::unix::{ffi::OsStrExt, process::{CommandExt, ExitStatusExt}}, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant}};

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
fn error(name: &str) -> J { n("error", &hex(name)) }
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
/// Order of a map does not count. An error is compared by its name, its message is only shown. The reason inside "other" is dropped, a double key makes "other".
fn canon(j: J) -> J {
    let A(v) = j else { return j };
    match &v[0] {
        S(k) if k == "other" => other(),
        S(k) if k == "error" => A(v[..2].to_vec()),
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
    fn go(s: &[u8], i: &mut usize) -> Option<J> {
        match *s.get(*i)? {
            b'"' => { let a = *i + 1; *i = a; while *s.get(*i)? != b'"' { *i += 1 } *i += 1; Some(S(String::from_utf8_lossy(&s[a..*i - 1]).into())) }
            b'[' => { *i += 1; let mut l = vec![]; while *s.get(*i)? != b']' { l.push(go(s, i)?); if *s.get(*i)? == b',' { *i += 1 } } *i += 1; Some(A(l)) }
            _ => None,
        }
    }
    let mut i = 0; let j = go(s, &mut i)?; (i == s.len()).then_some(j)
}

// ---- JSON without loss, for web answers and for examples in a request
#[derive(Clone, Copy, PartialEq)]
enum Num { Exact, AsF64, Whole, Double } // Whole: Python and Rust, 5 is not 5.0. Double: TypeScript, one kind of number
fn json(s: &str, num: Num, last_key_wins: bool) -> J {
    struct P<'a> { s: &'a [u8], i: usize, num: Num, last: bool, bad: bool }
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
        fn value(&mut self) -> Option<J> {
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
    let mut p = P { s: s.as_bytes(), i: 0, num, last: last_key_wins, bad: false };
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
    if whole && num != Num::Double { return Some(int(w)) }
    if num != Num::Exact {
        let x: f64 = w.parse().unwrap(); let zero = m.bytes().all(|c| c == b'0' || c == b'.');
        let inexact = !d.contains(['e', 'E']) && f.bytes().all(|c| c == b'0') && dec_to_hex(a) != dec_to_hex(&format!("{:.0}", x.abs()));
        return (x.is_finite() && (x != 0.0 || zero) && !inexact).then(|| f64_(x));
    }
    let all = format!("{a}{f}"); let t = all.trim_end_matches('0');
    let exp = e.parse::<i64>().unwrap().checked_sub(f.len() as i64)?.checked_add((all.len() - t.len()) as i64)?;
    let t = t.trim_start_matches('0');
    Some(n("dec", &format!("{}{}e{}", if w.starts_with('-') { "-" } else { "" }, if t.is_empty() { "0" } else { t }, if t.is_empty() { 0 } else { exp })))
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
    if let Some(p) = all("port").pop() { let p: u16 = String::from_utf8(p).unwrap().parse().unwrap(); std::net::TcpListener::bind(("127.0.0.1", p)).expect("the port is taken"); }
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
                    Ok(mut s) if child.try_wait().unwrap().is_none() => { let _ = s.set_read_timeout(Some(Duration::from_secs(5))); let mut b = vec![]; let ok = s.write_all(&q).is_ok(); let _ = s.read_to_end(&mut b); break if ok { b } else { vec![] } }
                    Ok(_) => break vec![], // another program answers on this port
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
struct World { dir: PathBuf, sandbox: bool, python: String, node: String, sysroot: String, binds: Vec<String> }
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
        if let Some((p, q)) = web { t += &format!("port {}\n", hex(p.to_string())); for q in q { t += &format!("request {}\n", hex(q)) } }
        let program = argv[1..].iter().find(|a| !a.starts_with(b"--")).filter(|a| a.starts_with(self.dir.as_os_str().as_bytes()) && !argv[0].ends_with(b"atlas_probe")).unwrap_or(&argv[0]);
        if program.starts_with(b"/") && !Path::new(std::ffi::OsStr::from_bytes(program)).exists() { return Ran { end: "missing program".into(), ..Ran::default() } }
        fs::write(&job, t).unwrap();
        let o = self.command(true).arg(&job).arg(&out).output().unwrap();
        let mut r = Ran::default();
        for (k, v) in lines(&out) { match k.as_str() { "end" => r.end = String::from_utf8(v).unwrap(), "alive" => r.alive = true, "stdout" => r.stdout = v, "stderr" => r.stderr = String::from_utf8_lossy(&v).into(), _ => r.answers.push(v) } }
        assert!(!r.end.is_empty(), "the helper itself failed: {}", String::from_utf8_lossy(&o.stderr)); r
    }
    /// What a function reported, and how its process ended.
    fn call(&self, lang: &str, name: &str, args: Vec<J>, timeout: u64) -> (Option<J>, String, Ran) {
        let k = turn(); let (rep, req) = (format!("report{k}"), format!("request{k}")); let (rep_n, req_n) = (rep.clone(), req.clone()); let (rep, req) = (self.dir.join(rep), self.dir.join(req)); fs::write(&req, dump(&A(args))).unwrap();
        let p = |x: &str| self.dir.join(x).to_str().unwrap().to_string(); let (rep_s, req_s) = (p(&rep_n), p(&req_n));
        let argv = match lang {
            "py" => vec![self.python.clone(), p("probe.py"), rep_s, req_s, p(if ["generate_tokens", "shadowed", "level"].contains(&name) { "shadow" } else { "py" }), match name { "generate_tokens" => "tokenize", "shadowed" | "level" => "m", _ => "shop.values" }.into(), name.into()],
            "ts" => vec![self.node.clone(), "--disable-warning=ExperimentalWarning".into(), p("probe.mjs"), rep_s, req_s, p("ts"), if name == "five" { "src/old.cts" } else if name == "onlyInDefault" { "src/def.ts" } else { "src/values.ts" }.into(), name.into()],
            _ => vec![p("rs/target/debug/examples/atlas_probe"), rep_s, req_s, name.into()],
        };
        let r = self.run(lang, &argv.iter().map(|a| a.as_bytes()).collect::<Vec<_>>(), b"", timeout, None);
        let t = fs::read(&rep).unwrap_or_default(); let mut reached = String::new(); let mut v = None; let mut count = 0;
        for l in t.split(|c| *c == b'\n') { if let Some(A(j)) = read_format(l) { match (&j[0], j.get(1)) {
            (S(k), Some(S(w))) if k == "reached" => reached = String::from_utf8(unhex(w)).unwrap(),
            (S(k), None) => reached = k.clone(),
            (S(k), Some(x)) => { count += 1; v = Some(A(vec![S(k.clone()), if depth(x) > 40 { other() } else { canon(x.clone()) }])) } _ => {} } } }
        if count != 1 { v = None } // a second result line: something ran twice
        (v, reached, r)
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
        ("e_returned", "p", list(vec![error("builtins.ValueError")])), ("e_returned", "t", list(vec![error("TypeError@builtin TypeError")])),
        ("j_1", "t", f64_(1.0)), ("j_15", "t", f64_(1.5)),
    ]
}
const OTHERS: [(&str, &str); 3] = [
    ("py", "o_mock o_badstr o_surrogate o_tuple o_set o_decimal o_date o_enum o_str o_ordered o_bytearray o_deep o_cyclic o_nested"),
    ("ts", "o_surrogate o_map o_set o_date o_class o_hole o_extra o_throwing o_symbol o_function o_getter o_deep o_cyclic o_nested"),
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
        let there = match lang { "py" => at == w.dir.join("py/shop/values.py").to_str().unwrap(), "ts" => at.starts_with("src/values.ts:"), _ => at == format!("shop::{id}") };
        let got = match v { Some(A(j)) if there && r.end == "exit 0" && j[0] == S("returned".into()) => j[1].clone(), _ => n("none", &r.end) }; (id.to_string(), want.clone(), got)
    })
}
fn settle(seen: Vec<(String, J, J)>) -> Vec<(String, J, J)> {
    // every unsupported value gets its own name, because two unsupported values are never "equal"
    seen.into_iter().map(|(id, w, g)| { let u = |j: J| if has_other(&j) { n("unsupported", &id) } else { j }; let (w, g) = (u(w), u(g)); (id, w, g) }).collect()
}

fn copy(from: &Path, to: &Path) { fs::create_dir_all(to).unwrap(); for e in fs::read_dir(from).unwrap() { let e = e.unwrap(); if e.file_name() == "target" { continue } let t = to.join(e.file_name()); if e.file_type().unwrap().is_dir() { copy(&e.path(), &t) } else { fs::copy(e.path(), t).unwrap(); } } }
fn planted(src: &str, p: Option<(&str, &str)>) -> String { match p { None => src.into(), Some((a, b)) => { assert_eq!(src.matches(a).count(), 1, "planted fault does not fit: {a}"); src.replace(a, b) } } }
fn rust_probe(w: &World, src: &str, extra: &str) -> Ran {
    let id = |s: &str| if s == "true" || s == "false" { format!("r#{s}") } else { s.into() };
    let mut m = String::from("// Atlas would read these from the source with its parser. Here they are written by hand.\nconst VARIANTS: &[(&str, &[&str])] = &[(\"shop::a::E\", &[\"NotFound\", \"Closed\", \"Map\"]), (\"shop::b::E\", &[\"NotFound\"])];\nfn main() { let a: Vec<String> = std::env::args().collect(); let v = args(&a[2]); let rep = a[1].clone();\n let r = std::panic::catch_unwind(|| match a[3].as_str() {\n");
    let mut names: Vec<(String, u8)> = ids("rs").iter().map(|x| (x.0.to_string(), 0)).collect();
    names.extend(OTHERS[2].1.split(' ').map(|x| (x.into(), 0)));
    names.extend("e_ok e_a e_b e_ay e_closed e_text e_dyn e_std e_map e_arc e_alice e_bob e_show e_tuple e_char panic_any noisy panics exits crash_after hang".split(' ').map(|x| (x.into(), 0)));
    names.extend("echo_int echo_u64 echo_f64 echo_f32 echo_bool echo_str echo_bytes echo_slice echo_opt echo_map".split(' ').map(|x| (x.into(), 1)));
    for (x, k) in names { m += &format!("  \"{x}\" => {{ write(&rep, \"[\\\"reached\\\",\\\"{}\\\"]\"); call{k}(shop::{}, &v).map(|r| match (&&R(std::cell::RefCell::new(Some(r)))).split() {{ Ok(r) => (\"returned\", enc!(r)), Err(e) => (\"raised\", enc_error!(e)) }}) }}\n", hex(format!("shop::{x}")), id(&x)) }
    m += extra; m += "  _ => panic!(\"unknown\") });\n finish(&a[1], r); }\n";
    fs::create_dir_all(w.dir.join("rs/examples")).unwrap(); fs::write(w.dir.join("rs/examples/atlas_probe.rs"), format!("{src}{m}")).unwrap();
    w.run("rs", &[format!("{}/bin/cargo", w.sysroot).as_bytes(), b"build", b"--offline", b"--bins", b"--example", b"atlas_probe"], b"", 300_000, None)
}

/// A deadline that also asks for a pipe instead of a file.
const PIPED: u64 = 9_999;
fn commands(w: &World, lang: &str, args: &[&[u8]], stdin: &[u8]) -> Ran { commands_for(w, lang, args, stdin, 10_000) }
fn commands_for(w: &World, lang: &str, args: &[&[u8]], stdin: &[u8], timeout: u64) -> Ran {
    let p = |x: &str| w.dir.join(x).to_str().unwrap().as_bytes().to_vec();
    let mut v: Vec<Vec<u8>> = match lang { "py" => vec![w.python.clone().into(), p("py/cli.py")], "ts" => vec![w.node.clone().into(), b"--disable-warning=ExperimentalWarning".into(), p("ts/src/cli.ts")], _ => vec![p("rs/target/debug/cli")] };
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

/// Status, kind of content and value. None: the answer was not complete.
fn answer(b: &[u8], l: Lossy) -> J {
    let none = |s: &str| n("none", s);
    if b.starts_with(b"HTTP/1.1 1") { return b.windows(4).position(|w| w == b"\r\n\r\n").map_or(none("no answer"), |c| answer(&b[c + 4..], l)) }
    let Some(cut) = b.windows(4).position(|w| w == b"\r\n\r\n") else { return none("no answer") };
    let head = String::from_utf8_lossy(&b[..cut]).to_string(); let mut body = b[cut + 4..].to_vec();
    let h: BTreeMap<String, String> = head.lines().skip(1).filter_map(|x| x.split_once(':')).map(|(k, v)| (k.to_lowercase(), v.trim().to_string())).collect();
    let status = head.split(' ').nth(1).unwrap_or("").to_string();
    if status == "204" || status == "304" { return A(vec![S(status), S(String::new()), text("")]) }
    if h.get("transfer-encoding").map(String::as_str) == Some("chunked") {
        let (mut i, mut o) = (0, vec![]);
        body = loop { let Some(e) = body[i..].windows(2).position(|w| w == b"\r\n") else { if l == Lossy::Short { break o } return none("cut off") }; let k = usize::from_str_radix(std::str::from_utf8(&body[i..i + e]).unwrap().split(';').next().unwrap().trim(), 16).unwrap(); i += e + 2; if k == 0 { break o } if k > body.len() || i + k + 2 > body.len() { return none("cut off") } o.extend(&body[i..i + k]); i += k + 2 };
    } else if let Some(k) = h.get("content-length") { if l != Lossy::Short && body.len() != k.parse::<usize>().unwrap() { return none("cut off") } } else if l != Lossy::Short { return none("nothing says where it ends") }
    let ct = h.get("content-type").cloned().unwrap_or_default(); let kind = ct.split(';').next().unwrap().trim().to_lowercase();
    let v = if kind == "application/json" || kind.ends_with("+json") { std::str::from_utf8(&body).map_or(other(), |s| json(s, if l == Lossy::Numbers { Num::AsF64 } else { Num::Exact }, l == Lossy::Double)) } else if kind.starts_with("text/") && ct.to_lowercase().contains("utf-8") { std::str::from_utf8(&body).map_or(other(), text) } else { bytes(&body) };
    A(vec![S(status), S(if l == Lossy::Media { String::new() } else { kind }), v])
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
    for (b, j) in [("5", int("5")), ("{\"a\":2}", map(vec![(text("a"), int("2"))])), ("12345678901234567890124", int("12345678901234567890124")), ("12345678901234567890123", int("12345678901234567890123")), ("1", int("1")), ("1.0", n("dec", "1e0")), ("1.00", n("dec", "1e0")), ("1e0", n("dec", "1e0")), ("0.10", n("dec", "1e-1")), ("0.1000000000000000055", n("dec", "1000000000000000055e-19")), (" [ 1 , 2 ] ", list(vec![int("1"), int("2")])), ("\"\\u00e9\"", text("é")), ("\"é\"", text("é"))] { v.push((format!("echo {b}"), want("200", "application/json", j), post("application/json", b.as_bytes()))) }
    for b in ["{\"a\":1,\"a\":2}", "\"\\ud800\"", "NaN", "1 2", "", "[1", "01", "\"\\u+041\"", "1.5e-9223372036854775808"] { v.push((format!("echo unreadable {b:?}"), want("200", "application/json", other()), post("application/json", b.as_bytes()))) }
    if lang == "py" { v.push(("unframed answer that breaks off".into(), n("none", "nothing says where it ends"), get("/unframed/x".into()))) }
    v.push(("cut off".into(), n("none", "cut off"), get("/short/x".into())));
    let p = |x: &str| w.dir.join(x).to_str().unwrap().to_string(); let po = port.to_string();
    let argv = match lang { "py" => vec![w.python.clone(), p("py/server.py"), po], "ts" => vec![w.node.clone(), p("ts/src/server.ts"), po], _ => vec![p("rs/target/debug/server"), po] };
    let r = w.run(lang, &argv.iter().map(|a| a.as_bytes()).collect::<Vec<_>>(), b"", 30_000, Some((port, v.iter().map(|x| x.2.clone()).collect())));
    if !r.alive { v[0].1 = n("none", "the server ended by itself") }
    v.into_iter().zip(r.answers).map(|((a, b, _), c)| (a, b, c)).collect()
}
fn web_seen(v: &[(String, J, Vec<u8>)], l: Lossy) -> Vec<(String, J, J)> { settle(v.iter().map(|(a, b, c)| (a.clone(), b.clone(), answer(c, l))).collect()) }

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
    let w = World { dir: dir.clone(), sandbox, python, node, sysroot, binds };
    let adapter = |f: &str| fs::read_to_string(here.join("adapters").join(f)).unwrap();
    let (py, ts, rs) = (adapter("probe.py"), adapter("probe.mjs"), adapter("probe.rs"));
    let mut wrong = 0; let mut check = |name: &str, ok: bool, seen: String| { if !ok { wrong += 1 } println!("{} {name}: {seen}", if ok { "  ok   " } else { "  WRONG" }) };

    println!("\n== values of functions, commands and addresses");
    fs::write(w.dir.join("probe.py"), &py).unwrap(); fs::write(w.dir.join("probe.mjs"), &ts).unwrap();
    if lang == "rs" { let b = rust_probe(&w, &rs, ""); assert_eq!(b.end, "exit 0", "{}", b.stderr); }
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
    if lang == "rs" { let (v, _, _) = w.call("rs", "echo_u64", vec![int("-5")], 10_000); check("rs refuses an argument that does not fit its type", v.is_none(), format!("{v:?}")); }

    println!("\n== errors: same error equal, different errors different");
    for (lang, f, names) in [("py", "fail", "value sub a b key"), ("ts", "fail", "value sub a b named_a named_b plain abort timeout other"), ("rs", "", "e_a e_b e_closed e_map e_text e_std panics")].into_iter().filter(|x| mine(x.0)) {
        let seen: Vec<_> = names.split(' ').map(|x| (x, if lang == "rs" { w.call(lang, x, vec![], 10_000) } else { w.call(lang, f, vec![text(x)], 10_000) }.0)).collect();
        for (x, v) in &seen { let again = if lang == "rs" { w.call(lang, x, vec![], 10_000) } else { w.call(lang, f, vec![text(x)], 10_000) }.0; let ok = matches!(v, Some(A(j)) if j[0] == S("raised".into())) && *v == again && seen.iter().filter(|y| y.1 == *v).count() == 1;
            check(&format!("{lang} {x}"), ok, match v { Some(A(j)) => match &j[1] { A(e) if e[0] == S("error".into()) => { let u = |k: usize| if let S(h) = &e[k] { String::from_utf8_lossy(&unhex(h)).to_string() } else { String::new() }; u(1) } x => dump(x) }, _ => "nothing".into() }) }
    }
    let same = match lang { "py" => ("value", "value_y"), "ts" => ("value", "value_y"), _ => ("e_a", "e_ay") };
    let of = |x: &str| if lang == "rs" { w.call(lang, x, vec![], 10_000).0 } else { w.call(lang, "fail", vec![text(x)], 10_000).0 };
    check("same name, other message: the same named error", of(same.0).is_some() && of(same.0) == of(same.1), String::new());
    if lang == "rs" { check("rs handwritten Debug does not become a name", of("e_alice").is_some() && of("e_alice") == of("e_bob"), String::new());
        check("rs error whose text cannot be read", of("e_show") == Some(A(vec![S("raised".into()), error("shop::Bad")])), String::new());
        for x in ["e_arc", "e_tuple", "e_char", "panic_any"] { check(&format!("rs {x} has no name: unsupported"), of(x).as_ref().is_some_and(has_other), String::new()) } }
    if lang == "py" { let v = w.call("py", "broken", vec![], 10_000).0; check("py returned error whose text cannot be read", v == Some(A(vec![S("returned".into()), error("shop.values.Broken")])), String::new()) }
    if lang == "rs" { let (v, _, _) = w.call("rs", "e_dyn", vec![], 10_000); check("rs Box<dyn Error> is unsupported and not guessed", v.as_ref().is_some_and(has_other), v.map_or("nothing".into(), |v| dump(&v))); }

    println!("\n== the report shows more than the value");
    let five = |l: &str| Some(A(vec![S("returned".into()), if l == "ts" { f64_(5.0) } else { int("5") }]));
    {
        let (v, at, r) = w.call(lang, "noisy", vec![], 10_000); check(&format!("{lang} forged line on standard output is only output"), v == five(lang) && r.end == "exit 0" && !r.stdout.is_empty(), format!("reached {at}"));
        let (v, _, r) = w.call(lang, "crash_after", vec![], 10_000); check(&format!("{lang} right value, then a crash"), v == five(lang) && r.end == "signal 6", r.end);
        let (v, _, r) = w.call(lang, "exits", vec![], 10_000); check(&format!("{lang} process ends with 0 inside the call: no observation"), v.is_none() && r.end == "exit 0", r.end);
        let (v, _, r) = w.call(lang, "hang", vec![], 1500); check(&format!("{lang} no end: no observation"), v.is_none() && r.end == "timeout", r.end);
        if lang != "rs" { let (v, at, r) = w.call(lang, "gone", vec![], 10_000); check(&format!("{lang} missing entry point"), v.is_none() && at == "missing", r.end);
            let (v, _, _) = w.call(lang, "later", vec![text("x")], 10_000); check(&format!("{lang} async function is told apart from a plain one"), v == Some(A(vec![S("awaited".into()), text("x")])), String::new()) }
    }
    if lang == "ts" { let (v, at, _) = w.call("ts", "five", vec![], 10_000); check("ts CommonJS module", v == five("ts") && at.starts_with("src/old.cts"), at); }
    if lang == "py" { let (v, at, _) = w.call("py", "cached", vec![int("5")], 10_000); check("py decorated function", v == five("py") && at.ends_with("values.py"), at); }

    let (v, _, r) = match lang { "py" => w.call("py", "coro", vec![], 10_000), "ts" => w.call("ts", "thenable", vec![], 10_000), _ => (None, String::new(), Ran::default()) };
    if lang == "py" { check("py plain function that hands out a coroutine", matches!(&v, Some(A(j)) if j[0] == S("awaited".into())), r.end);
        let (v, _, _) = w.call("py", "twice", vec![], 10_000); check("py two results from one call: no observation", v.is_none(), String::new());
        let (v, _, _) = w.call("py", "shadowed", vec![], 10_000); check("py project module named like a standard one does not disturb the reporter", v == Some(A(vec![S("awaited".into()), int("5")])), String::new());
        let (v, at, _) = w.call("py", "generate_tokens", vec![], 10_000); check("py project module with the name of a standard one is the one that runs", v == five("py") && at.ends_with("shadow/tokenize.py"), at);
        let (v, _, _) = w.call("py", "level", vec![], 10_000); check("py project module with a standard name, imported by the project", v == Some(A(vec![S("returned".into()), text("project 10")])), String::new());
    } else if lang == "ts" { check("ts object with then() is unsupported", v.as_ref().is_some_and(has_other), r.end);
        let (v, at, _) = w.call("ts", "onlyInDefault", vec![], 10_000); check("ts name that exists only inside the default export", v.is_none() && at == "missing", at) }
    // a server that answers and then crashes, and a program file that is not there
    let p = |x: &str| w.dir.join(x).to_str().unwrap().to_string(); let port = (18441 + ["py", "ts", "rs"].iter().position(|l| mine(l)).unwrap()) as u16; let po = port.to_string();
    let argv = match lang { "py" => vec![w.python.clone(), p("py/server.py"), po], "ts" => vec![w.node.clone(), p("ts/src/server.ts"), po], _ => vec![p("rs/target/debug/server"), po] };
    let r = w.run(lang, &argv.iter().map(|a| a.as_bytes()).collect::<Vec<_>>(), b"", 10_000, Some((port, vec![b"GET /die/x HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n".to_vec()])));
    check(&format!("{lang} server answers and then crashes"), !r.alive && r.end == "signal 6" && r.answers[0].starts_with(b"HTTP"), r.end);
    if lang != "rs" { let v = w.call(lang, "later_fail", vec![], 10_000).0; check("error after waiting is told apart from an error at once", matches!(&v, Some(A(j)) if j[0] == S("raised-awaited".into())), String::new()) }
    let (f, moved) = match lang { "py" => (p("py/cli.py"), p("moved")), "ts" => (p("ts/src/cli.ts"), p("moved")), _ => (p("rs/target/debug/cli"), p("moved")) }; fs::rename(&f, &moved).unwrap();
    let r = commands(&w, lang, &[b"exit", b"1"], b""); fs::rename(&moved, &f).unwrap(); check(&format!("{lang} program file missing: not taken for an exit code"), r.end == "missing program", r.end);

    println!("\n== numbers in an example, read for the language");
    for (lang, s, want) in [("py", "5", Some(int("5"))), ("py", "5.0", Some(f64_(5.0))), ("ts", "5", Some(f64_(5.0))), ("ts", "5.0", Some(f64_(5.0))), ("ts", "9007199254740992", Some(f64_(9007199254740992.0))), ("ts", "9007199254740993", None), ("ts", "[9007199254740993]", None), ("ts", "9007199254740993.0", None), ("ts", "[5]", Some(list(vec![f64_(5.0)]))), ("ts", "{\"a\":5}", Some(map(vec![(text("a"), f64_(5.0))]))), ("py", "[5.0,5]", Some(list(vec![f64_(5.0), int("5")]))), ("py", "1e400", None), ("py", "1e-400", None), ("ts", "1e300", Some(f64_(1e300))), ("ts", "-0", Some(f64_(-0.0))), ("py", "nan", None), ("py", "+5", None), ("py", "007", None), ("py", ".5", None), ("rs", "9007199254740993", Some(int("9007199254740993"))), ("rs", "\"5\"", Some(text("5")))].into_iter().filter(|x| mine(x.0)) { let g = literal(lang, s); check(&format!("{lang} {s}"), g == want, g.map_or("refused".into(), |g| dump(&g))) }

    println!("\n== planted faults: each must be refused");
    let mut caught = |name: String, bad: usize| check(&name, bad > 0, format!("{bad} different values look the same"));
    if lang == "py" { for (name, a, b) in [
        ("true becomes 1", "if t is bool: return [\"bool\", \"true\" if v else \"false\"]", "if t is bool: t, v = int, int(v)"),
        ("float with 15 digits", "struct.pack(\">d\", v)", "struct.pack(\">d\", float('%.15g' % v))"),
        ("tuple becomes list", "if t is list:", "if t in (list, tuple):"),
        ("subclass of text accepted", "if t is str:", "if isinstance(v, str):"),
        ("keys become text", "[enc(k, depth + 1, seen), enc(x", "[enc(str(k), depth + 1, seen), enc(x"),
        ("whole number through a float", "format(abs(v), \"x\")", "format(int(float(abs(v))) if abs(v) < 2**1000 else abs(v), \"x\")"),
    ] { fs::write(w.dir.join("probe.py"), planted(&py, Some((a, b)))).unwrap(); caught(format!("py {name}"), merged(&settle(functions(&w, "py")))) }
    }
    if lang == "py" { fs::write(w.dir.join("probe.py"), planted(&py, Some(("if name not in ns:", "ns = dict(ns); ns.setdefault(name, getattr(m, name))\nif name not in ns:")))).unwrap();
    caught("py fallback answers for a missing entry point".into(), usize::from(w.call("py", "gone", vec![], 10_000).0.is_some())); }
    if lang == "ts" { caught("ts command, output through a pipe".into(), usize::from(commands_for(&w, "ts", &[b"big"], b"", PIPED).stdout.len() != 3_000_000)); for (name, a, b) in [
        ("bigint becomes number", "case \"bigint\": return [\"int\", v.toString(16)];", "case \"bigint\": { const b = Buffer.alloc(8); b.writeDoubleBE(Number(v)); return [\"f64\", b.toString(\"hex\")]; }"),
        ("undefined becomes null", "return [\"undefined\"]", "return [\"nothing\"]"),
        ("minus zero lost", "b.writeDoubleBE(v)", "b.writeDoubleBE(v + 0)"),
        ("holes accepted", "if (!plain || keys.length !== v.length + 1 || !keys.every((k) => k === \"length\" || String(k >>> 0) === k))", "if (false)"),
        ("any object accepted", "if ((proto === Object.prototype || proto === null) && plain)", "if (true)"),
    ] { fs::write(w.dir.join("probe.mjs"), planted(&ts, Some((a, b)))).unwrap(); caught(format!("ts {name}"), merged(&settle(functions(&w, "ts")))) }
    }
    if lang == "ts" { fs::write(w.dir.join("probe.mjs"), planted(&ts, Some(("where(c)", "\"\"")))).unwrap();
    caught("ts place of an error class dropped".into(), usize::from(w.call("ts", "fail", vec![text("a")], 10_000).0.is_some() && w.call("ts", "fail", vec![text("a")], 10_000).0 == w.call("ts", "fail", vec![text("b")], 10_000).0)); }
    if lang == "rs" { for (name, a, b) in [
        ("f32 widened", "fn to(&self) -> V { V::F32(*self) }", "fn to(&self) -> V { V::F64(*self as f64) }"),
        ("bytes become a list", " fn list(v: &[u8]) -> V { V::Bytes(v.to_vec()) }", ""),
        ("Some(None) becomes None", "V::Nothing => V::Other(\"Some of nothing\".into()), v => v", "v => v"),
        ("error without its type", "format!(\"{t}::{head}\")", "head.clone()"),
        ("whole number cut to 64 bits", "V::Int(format!(\"{self:x}\")) } })* } }", "V::Int(format!(\"{:x}\", *self as u64)) } })* } }"),
    ] { let r = rust_probe(&w, &planted(&rs, Some((a, b))), ""); assert_eq!(r.end, "exit 0", "{}", r.stderr);
        let mut bad = merged(&settle(functions(&w, "rs"))); if name.starts_with("error") { bad = usize::from(w.call("rs", "e_a", vec![], 10_000).0.is_some() && w.call("rs", "e_a", vec![], 10_000).0 == w.call("rs", "e_b", vec![], 10_000).0) } caught(format!("rs {name}"), bad) }
    }
    {
        for (name, l) in [("output trimmed", Lossy::Trim), ("broken bytes replaced", Lossy::Utf8), ("signal reported as exit 128+n", Lossy::Signal)] { caught(format!("{lang} command, {name}"), merged(&command_seen(&cmds, l))) }
        for (name, l) in [("numbers through a float", Lossy::Numbers), ("last of two keys wins", Lossy::Double), ("cut-off answer accepted", Lossy::Short), ("kind of content ignored", Lossy::Media)] { caught(format!("{lang} address, {name}"), merged(&web_seen(&webs, l))) }
    }

    if lang == "rs" { println!("\n== what a Rust probe cannot reach (compiler codes)");
    for (name, call, code) in [("private function", "shop::private", "E0603"), ("missing function", "shop::gone", "E0425")] {
        let r = rust_probe(&w, &rs, &format!("  \"extra\" => call0({call}, &v).map(|r| (\"returned\", enc!(r))),\n")); check(name, r.end == "exit 101" && r.stderr.contains(code), code.into()) } }
    wrong += total;
    println!("\nRESULT: {}", if wrong == 0 { "every check as expected".into() } else { format!("{wrong} WRONG") });
    let _ = fs::remove_dir_all(&dir); std::process::exit(i32::from(wrong > 0));
}
