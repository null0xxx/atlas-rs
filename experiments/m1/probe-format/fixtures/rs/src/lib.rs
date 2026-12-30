use std::collections::{BTreeMap, HashMap};
pub mod a { #[derive(Debug)] pub enum E { NotFound(&'static str), Closed, Map(std::collections::HashMap<i32, i32>) } impl std::fmt::Display for E { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "a") } } impl std::error::Error for E {} }
pub mod b { #[derive(Debug)] pub enum E { NotFound(&'static str) } impl std::fmt::Display for E { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "b") } } impl std::error::Error for E {} }
#[derive(Debug, Clone)] pub struct Point { pub x: i32 }
pub struct Silent;
pub struct Hand(pub &'static str); // Debug written by hand
impl std::fmt::Debug for Hand { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{} not found", self.0) } }
impl std::fmt::Display for Hand { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{} not found", self.0) } }
impl std::error::Error for Hand {}
#[derive(Debug)] pub struct Bad;
impl std::fmt::Display for Bad { fn fmt(&self, _: &mut std::fmt::Formatter) -> std::fmt::Result { panic!("in display") } }
impl std::error::Error for Bad {}
macro_rules! values { ($($n:ident: $t:ty = $e:expr;)*) => { $(pub fn $n() -> $t { $e })* } }
values! {
 nothing: Option<i64> = None; r#true: bool = true; r#false: bool = false;
 int_0: i64 = 0; int_1: u8 = 1; int_5: i32 = 5; int_neg5: i8 = -5; int_2p53: u64 = 1 << 53; int_2p53_1: i64 = (1 << 53) + 1; int_u64max: u64 = u64::MAX; int_2p64: u128 = 1 << 64; int_i128min: i128 = i128::MIN;
 f_0: f64 = 0.0; f_neg0: f64 = -0.0; f_1: f64 = 1.0; f_5: f64 = 5.0; f_01: f64 = 0.1; f_03: f64 = 0.3; f_sum: f64 = 0.1 + 0.2; f_tiny: f64 = 5e-324; f_max: f64 = f64::MAX; f_inf: f64 = f64::INFINITY; f_ninf: f64 = f64::NEG_INFINITY; f_nan: f64 = f64::NAN; f_2p53: f64 = 9007199254740992.0;
 f32_01: f32 = 0.1; f32_1: f32 = 1.0; f32_nan: f32 = f32::NAN;
 t_empty: &'static str = ""; t_5: String = "5".into(); t_true: &'static str = "true"; t_null: &'static str = "null"; t_nul: &'static str = "a\0b"; t_lf: &'static str = "a\nb"; t_crlf: &'static str = "a\r\nb"; t_nfc: &'static str = "\u{e9}"; t_nfd: &'static str = "e\u{301}"; t_emoji: &'static str = "\u{1f600}"; t_a: &'static str = "a"; t_a_space: &'static str = "a "; t_a_lf: &'static str = "a\n"; t_quote: &'static str = "\"\\";
 b_empty: Vec<u8> = vec![]; b_5: &'static [u8] = b"5"; b_bad: [u8; 2] = [0, 255]; b_bad2: Vec<u8> = vec![0, 254];
 l_empty: Vec<i64> = vec![]; l_1: Vec<i64> = vec![1]; l_true: Vec<bool> = vec![true]; l_f1: Vec<f64> = vec![1.0]; l_t1: Vec<&'static str> = vec!["1"]; l_l1: Vec<Vec<i64>> = vec![vec![1]]; l_ltrue: Vec<Vec<bool>> = vec![vec![true]]; l_nothing: Vec<Option<i64>> = vec![None]; l_lempty: Vec<Vec<i64>> = vec![vec![]]; l_12: [i64; 2] = [1, 2]; l_21: Vec<i64> = vec![2, 1];
 m_empty: HashMap<String, i64> = HashMap::new(); m_a1: HashMap<String, i64> = [("a".to_string(), 1)].into(); m_atrue: BTreeMap<&'static str, bool> = [("a", true)].into(); m_af1: HashMap<&'static str, f64> = [("a", 1.0)].into(); m_anothing: HashMap<&'static str, Option<i64>> = [("a", None)].into(); m_ab: HashMap<&'static str, i64> = [("a", 1), ("b", 2)].into(); m_ba: HashMap<&'static str, i64> = [("b", 2), ("a", 1)].into(); m_k1: HashMap<i64, &'static str> = [(1, "x")].into(); m_kt1: HashMap<&'static str, &'static str> = [("1", "x")].into(); m_proto: HashMap<&'static str, i64> = [("__proto__", 1)].into();
 o_tuple: (i64, i64) = (1, 2); o_char: char = 'a'; o_struct: Point = Point { x: 1 }; o_silent: Silent = Silent; o_somenone: Option<Option<i64>> = Some(None); o_nested: Vec<Point> = vec![Point { x: 1 }]; o_somesome: Option<Option<()>> = Some(Some(()));
 e_ok: Result<i64, a::E> = Ok(5); e_a: Result<i64, a::E> = Err(a::E::NotFound("x")); e_b: Result<i64, b::E> = Err(b::E::NotFound("x")); e_ay: Result<i64, a::E> = Err(a::E::NotFound("y")); e_closed: Result<i64, a::E> = Err(a::E::Closed); e_text: Result<i64, String> = Err("x".into()); e_dyn: Result<i64, Box<dyn std::error::Error>> = Err("x".into()); e_std: Result<i64, std::num::ParseIntError> = "z".parse::<i64>();
 e_map: Result<i64, a::E> = Err(a::E::Map((0..9).map(|x| (x, x)).collect())); e_arc: Result<i64, std::sync::Arc<dyn std::error::Error + Send + Sync>> = Err(std::sync::Arc::new(a::E::NotFound("x"))); e_alice: Result<i64, Hand> = Err(Hand("alice")); e_bob: Result<i64, Hand> = Err(Hand("bob")); e_show: Result<i64, Bad> = Err(Bad); e_tuple: Result<i64, (i32, i32)> = Err((1, 2)); e_char: Result<i64, char> = Err('a'); panic_any: i64 = std::panic::panic_any(5);
 noisy: i64 = { println!("[\"returned\",[\"int\",\"6\"]]"); eprintln!("noise"); 5 }; panics: i64 = panic!("x"); exits: i64 = std::process::exit(0);
 crash_after: i64 = { extern "C" { fn atexit(f: extern "C" fn()) -> i32; } extern "C" fn die() { std::process::abort() } unsafe { atexit(die); } 5 };
}
pub use helper::dep_fn;
pub fn price() -> i64 { helper::price() }
pub fn util() -> i64 { if cfg!(feature = "test-util") { 5 } else { 0 } }
pub fn wraps() -> i64 { let x = std::hint::black_box(255u8); (x + 1).into() }
pub enum Pay { Timeout, Connection, Rejected(String) } // Debug prints the text, as error chains often do
impl std::fmt::Display for Pay { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { match self { Pay::Timeout => write!(f, "Timeout"), Pay::Connection => write!(f, "Timeout while connecting"), Pay::Rejected(s) => write!(f, "{s}") } } }
impl std::fmt::Debug for Pay { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "{self}") } }
impl std::error::Error for Pay {}
pub fn p_timeout() -> Result<i64, Pay> { Err(Pay::Timeout) }
pub fn p_connection() -> Result<i64, Pay> { Err(Pay::Connection) }
pub fn p_rejected() -> Result<i64, Pay> { Err(Pay::Rejected("Timeout is not a card".into())) }
pub fn hang() { loop { std::hint::spin_loop() } }
pub fn echo_int(x: i128) -> i128 { x }
pub fn echo_u64(x: u64) -> u64 { x }
pub fn echo_f64(x: f64) -> f64 { x }
pub fn echo_f32(x: f32) -> f32 { x }
pub fn echo_bool(x: bool) -> bool { x }
pub fn echo_str(x: &str) -> &str { x }
pub fn echo_bytes(x: Vec<u8>) -> Vec<u8> { x }
pub fn echo_slice(x: &[i64]) -> Vec<i64> { x.to_vec() }
pub fn echo_opt(x: Option<String>) -> Option<String> { x }
pub fn echo_map(x: HashMap<String, bool>) -> HashMap<String, bool> { x }
#[allow(dead_code)] fn private() -> i64 { 5 }
pub fn text(n: &str) -> &'static str { match n { "t_empty" => t_empty(), "t_5" => "5", "t_true" => t_true(), "t_null" => t_null(), "t_nul" => t_nul(), "t_lf" => t_lf(), "t_crlf" => t_crlf(), "t_nfc" => t_nfc(), "t_nfd" => t_nfd(), "t_emoji" => t_emoji(), "t_a" => t_a(), "t_a_space" => t_a_space(), "t_a_lf" => t_a_lf(), "t_quote" => t_quote(), _ => panic!() } }
pub fn blob(n: &str) -> Vec<u8> { match n { "b_empty" => b_empty(), "b_5" => b_5().into(), "b_bad" => b_bad().into(), "b_bad2" => b_bad2(), _ => text(n).into() } }
/// Arguments, features, version of a dependency, compiler flag and variable of the project's Cargo settings
pub fn seen() -> Vec<String> { vec![std::env::args().count().to_string(), price().to_string(), util().to_string(), rate::price().to_string(), cfg!(fast_build).to_string(), option_env!("SHOP_RATE").unwrap_or("none").into()] }
pub enum NoShow { Gone } // neither Debug nor Display
pub fn e_noshow() -> Result<i64, NoShow> { Err(NoShow::Gone) }
