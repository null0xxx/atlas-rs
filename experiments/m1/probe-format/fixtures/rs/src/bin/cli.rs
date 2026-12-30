use std::io::{Read, Write};
fn main() {
    let a: Vec<_> = std::env::args_os().skip(1).collect();
    let arg = |i: usize| a[i].to_str().unwrap();
    let mut o = std::io::stdout().lock();
    match arg(0) {
        "emit" => o.write_all(&shop::blob(arg(1))).unwrap(),
        "echo" => { let mut b = vec![]; std::io::stdin().read_to_end(&mut b).unwrap(); o.write_all(&b).unwrap() }
        "args" => o.write_all(&a[1..].iter().map(|x| x.as_encoded_bytes()).collect::<Vec<_>>().join(&0)).unwrap(),
        "big" => { o.write_all("x".repeat(3_000_000).as_bytes()).unwrap(); drop(o); std::process::exit(3) }
        "exit" => std::process::exit(arg(1).parse().unwrap()),
        "signal" => { extern "C" { fn raise(n: i32) -> i32; } let n = arg(1).parse().unwrap(); unsafe { raise(n); raise(n); } /* the first SIGSEGV only removes the handler of the Rust runtime */ }
        _ => panic!(),
    }
}
