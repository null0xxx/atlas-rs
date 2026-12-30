use std::{io::{BufRead, BufReader, Read, Write}, net::TcpListener};
fn json(n: &str) -> String { match n { // what serde_json writes for these values
    "nothing" => "null".into(), "true" | "false" => n.into(), "int_0" => "0".into(), "int_1" => "1".into(), "int_5" => "5".into(), "int_neg5" => "-5".into(), "int_2p53" => (1u64 << 53).to_string(), "int_2p53_1" => ((1u64 << 53) + 1).to_string(), "int_u64max" => u64::MAX.to_string(), "int_2p64" => (1u128 << 64).to_string(),
    "f_1" => "1.0".into(), "f_5" => "5.0".into(), "f_01" => "0.1".into(), "f_03" => "0.3".into(), "f_sum" => format!("{}", 0.1 + 0.2), "f_neg0" => "-0.0".into(), "f_0" => "0.0".into(), "f_tiny" => "5e-324".into(),
    "l_empty" => "[]".into(), "l_1" => "[1]".into(), "l_true" => "[true]".into(), "l_f1" => "[1.0]".into(), "l_t1" => "[\"1\"]".into(), "l_l1" => "[[1]]".into(), "l_nothing" => "[null]".into(), "l_lempty" => "[[]]".into(), "l_12" => "[1,2]".into(), "l_21" => "[2,1]".into(),
    "m_empty" => "{}".into(), "m_a1" => "{\"a\":1}".into(), "m_atrue" => "{\"a\":true}".into(), "m_ab" => "{\"a\":1,\"b\":2}".into(), "m_ba" => "{\"b\":2,\"a\":1}".into(),
    _ => format!("\"{}\"", shop::text(n).chars().map(|c| match c { '"' | '\\' => format!("\\{c}"), c if (c as u32) < 32 => format!("\\u{:04x}", c as u32), c => c.to_string() }).collect::<String>()) } }
fn main() {
    let l = TcpListener::bind(("127.0.0.1", std::env::args().nth(1).unwrap().parse().unwrap())).unwrap();
    for s in l.incoming() {
        let mut s = s.unwrap(); let mut r = BufReader::new(s.try_clone().unwrap());
        let mut first = String::new(); if r.read_line(&mut first).unwrap_or(0) == 0 { continue }
        let (mut n, mut kind) = (0, String::new());
        loop { let mut h = String::new(); r.read_line(&mut h).unwrap(); let h = h.trim(); if h.is_empty() { break } let (k, v) = h.split_once(": ").unwrap(); match k.to_lowercase().as_str() { "content-length" => n = v.parse().unwrap(), "content-type" => kind = v.into(), _ => {} } }
        let mut body = vec![0; n]; r.read_exact(&mut body).unwrap();
        let p: Vec<&str> = first.split(' ').nth(1).unwrap().split('/').collect();
        let (status, kind, body, extra) = if first.starts_with("POST") { (200, kind, body, 0) } else { match p[1] {
            "json" => (200, "application/json".into(), json(p[2]).into_bytes(), 0), "plain" => (200, "text/plain; charset=utf-8".into(), shop::text(p[2]).into(), 0), "bytes" => (200, "application/octet-stream".into(), shop::blob(p[2]), 0),
            "status" => (p[2].parse().unwrap(), "application/json".into(), if p[2] == "204" { vec![] } else { b"5".to_vec() }, 0), "die" => (200, "application/json".into(), b"5".to_vec(), 0), _ => (200, "application/json".into(), b"5".to_vec(), 8) } };
        write!(s, "HTTP/1.1 {status} X\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len() + extra).unwrap(); s.write_all(&body).unwrap(); if p[1] == "die" { drop(r); drop(s); std::process::abort() }
    }
}
