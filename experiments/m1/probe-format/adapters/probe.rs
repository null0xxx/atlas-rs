// PROTOTYPE, throwaway. Copied into examples/ of a disposable copy, followed by a generated main.
#![allow(dead_code, unused_imports)]
use std::{any::type_name, collections::{BTreeMap, HashMap}, fmt::Debug, io::Write};
#[derive(Clone)]
pub enum V { Nothing, Bool(bool), Int(String), F64(f64), F32(f32), Text(String), Bytes(Vec<u8>), List(Vec<V>), Map(Vec<(V, V)>), Error(String, String), Other(String) }
fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }
fn unhex(s: &str) -> Vec<u8> { (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect() }
impl V {
    fn dump(&self) -> String {
        match self {
            V::Nothing => "[\"nothing\"]".into(),
            V::Bool(b) => format!("[\"bool\",\"{b}\"]"),
            V::Int(s) => format!("[\"int\",\"{s}\"]"),
            V::F64(x) => if x.is_nan() { "[\"f64\",\"nan\"]".into() } else { format!("[\"f64\",\"{:016x}\"]", x.to_bits()) },
            V::F32(x) => if x.is_nan() { "[\"f32\",\"nan\"]".into() } else { format!("[\"f32\",\"{:08x}\"]", x.to_bits()) },
            V::Text(s) => format!("[\"text\",\"{}\"]", hex(s.as_bytes())),
            V::Bytes(b) => format!("[\"bytes\",\"{}\"]", hex(b)),
            V::List(l) => format!("[\"list\",[{}]]", l.iter().map(V::dump).collect::<Vec<_>>().join(",")),
            V::Map(m) => format!("[\"map\",[{}]]", m.iter().map(|(k, v)| format!("[{},{}]", k.dump(), v.dump())).collect::<Vec<_>>().join(",")),
            V::Error(n, m) => format!("[\"error\",\"{}\",\"{}\"]", hex(n.as_bytes()), hex(m.as_bytes())),
            V::Other(s) => format!("[\"other\",\"{}\"]", s.replace(['"', '\\'], "?")),
        }
    }
}
pub trait To { fn to(&self) -> V; fn list(v: &[Self]) -> V where Self: Sized { V::List(v.iter().map(To::to).collect()) } }
macro_rules! signed { ($($t:ty)*) => { $(impl To for $t { fn to(&self) -> V { V::Int(format!("{}{:x}", if *self < 0 { "-" } else { "" }, self.unsigned_abs())) } })* } }
macro_rules! unsigned { ($($t:ty)*) => { $(impl To for $t { fn to(&self) -> V { V::Int(format!("{self:x}")) } })* } }
signed!(i8 i16 i32 i64 i128 isize);
unsigned!(u16 u32 u64 u128 usize);
impl To for u8 { fn to(&self) -> V { V::Int(format!("{self:x}")) } fn list(v: &[u8]) -> V { V::Bytes(v.to_vec()) } }
impl To for () { fn to(&self) -> V { V::Nothing } }
impl To for bool { fn to(&self) -> V { V::Bool(*self) } }
impl To for f64 { fn to(&self) -> V { V::F64(*self) } }
impl To for f32 { fn to(&self) -> V { V::F32(*self) } }
impl To for str { fn to(&self) -> V { V::Text(self.into()) } }
impl To for String { fn to(&self) -> V { V::Text(self.clone()) } }
impl<T: To + ?Sized> To for &T { fn to(&self) -> V { (**self).to() } }
impl<T: To> To for [T] { fn to(&self) -> V { T::list(self) } }
impl<T: To, const N: usize> To for [T; N] { fn to(&self) -> V { T::list(self) } }
impl<T: To> To for Vec<T> { fn to(&self) -> V { T::list(self) } }
impl<T: To> To for Option<T> { fn to(&self) -> V { match self { None => V::Nothing, Some(x) => match x.to() { V::Nothing => V::Other("Some of nothing".into()), v => v } } } }
impl<K: To, T: To, S> To for HashMap<K, T, S> { fn to(&self) -> V { V::Map(self.iter().map(|(k, v)| (k.to(), v.to())).collect()) } }
impl<K: To, T: To> To for BTreeMap<K, T> { fn to(&self) -> V { V::Map(self.iter().map(|(k, v)| (k.to(), v.to())).collect()) } }

// Autoref specialization on concrete types: the most specific encoder that exists is taken, and no type breaks the build.
pub struct W<'a, T>(pub &'a T);
pub trait Plain { fn enc(&self) -> V; }
impl<T: To> Plain for &&W<'_, T> { fn enc(&self) -> V { self.0.to() } }
pub trait Named { fn enc(&self) -> V; }
impl<T: std::error::Error> Named for &W<'_, T> { fn enc(&self) -> V {
    let (t, d) = (type_name::<T>(), format!("{:?}", self.0));
    let head: String = d.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
    if t.contains("dyn ") { return V::Other(t.into()) } // the real type is hidden
    let variant = VARIANTS.iter().any(|v| v.0 == t && v.1.contains(&head.as_str()));
    let m = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.0.to_string())).unwrap_or("(no message)".into());
    V::Error(if variant { format!("{t}::{head}") } else { t.into() }, m)
} }
pub trait Any { fn enc(&self) -> V; }
impl<T> Any for W<'_, T> { fn enc(&self) -> V { V::Other(type_name::<T>().into()) } }
// A value: never through Debug, which would guess. An error: only a type that implements Error. Debug gives the variant,
// and only if the generated VARIANTS (read from the source of the enum) knows it. Otherwise the type alone is the name.
#[macro_export] macro_rules! enc { ($e:expr) => { (&&X(&$e)).enc() } }
#[macro_export] macro_rules! enc_error { ($e:expr) => { (&&&W(&$e)).enc() } }
pub struct X<'a, T>(pub &'a T);
impl<T: To> Plain for &X<'_, T> { fn enc(&self) -> V { self.0.to() } }
impl<T> Any for X<'_, T> { fn enc(&self) -> V { V::Other(type_name::<T>().into()) } }
// Splits a Result into value and error. Anything else is a value.
pub struct R<T>(pub std::cell::RefCell<Option<T>>);
pub trait IsResult { type T; type E; fn split(&self) -> Result<Self::T, Self::E>; }
impl<T, E> IsResult for &R<Result<T, E>> { type T = T; type E = E; fn split(&self) -> Result<T, E> { self.0.take().unwrap() } }
pub trait NoResult { type T; fn split(&self) -> Result<Self::T, ()>; }
impl<T> NoResult for R<T> { type T = T; fn split(&self) -> Result<T, ()> { Ok(self.0.take().unwrap()) } }

pub trait Fr: Sized { fn fr(v: &V) -> Option<Self>; fn list(v: &V) -> Option<Vec<Self>> { if let V::List(l) = v { l.iter().map(Self::fr).collect() } else { None } } }
macro_rules! ints { ($($t:ty)*) => { $(impl Fr for $t { fn fr(v: &V) -> Option<Self> { if let V::Int(s) = v { <$t>::from_str_radix(s, 16).ok() } else { None } } })* } }
ints!(i8 i16 i32 i64 i128 isize u16 u32 u64 u128 usize);
impl Fr for u8 { fn fr(v: &V) -> Option<u8> { if let V::Int(s) = v { u8::from_str_radix(s, 16).ok() } else { None } } fn list(v: &V) -> Option<Vec<u8>> { if let V::Bytes(b) = v { Some(b.clone()) } else { None } } }
impl Fr for bool { fn fr(v: &V) -> Option<Self> { if let V::Bool(b) = v { Some(*b) } else { None } } }
impl Fr for f64 { fn fr(v: &V) -> Option<Self> { if let V::F64(b) = v { Some(*b) } else { None } } }
impl Fr for f32 { fn fr(v: &V) -> Option<Self> { if let V::F32(b) = v { Some(*b) } else { None } } }
impl Fr for String { fn fr(v: &V) -> Option<Self> { if let V::Text(b) = v { Some(b.clone()) } else { None } } }
impl Fr for &'static str { fn fr(v: &V) -> Option<Self> { Some(String::leak(String::fr(v)?)) } }
impl<T: Fr> Fr for Vec<T> { fn fr(v: &V) -> Option<Self> { T::list(v) } }
impl<T: Fr> Fr for &'static [T] { fn fr(v: &V) -> Option<Self> { Some(Vec::leak(T::list(v)?)) } }
impl<T: Fr> Fr for Option<T> { fn fr(v: &V) -> Option<Self> { if let V::Nothing = v { Some(None) } else { Some(Some(T::fr(v)?)) } } }
impl<K: Fr + Eq + std::hash::Hash, T: Fr> Fr for HashMap<K, T> { fn fr(v: &V) -> Option<Self> { if let V::Map(m) = v { m.iter().map(|(k, x)| Some((K::fr(k)?, T::fr(x)?))).collect() } else { None } } }
pub fn call0<O>(f: impl Fn() -> O, _: &[V]) -> Option<O> { Some(f()) }
pub fn call1<A: Fr, O>(f: impl Fn(A) -> O, a: &[V]) -> Option<O> { Some(f(A::fr(&a[0])?)) }

fn parse(s: &[u8], i: &mut usize) -> V {
    // ["kind","hex"] or ["list",[..]] or ["map",[[k,v],..]]
    fn word(s: &[u8], i: &mut usize) -> String { *i += 1; let a = *i; while s[*i] != b'"' { *i += 1 } *i += 1; String::from_utf8(s[a..*i - 1].to_vec()).unwrap() }
    *i += 1; let k = word(s, i);
    if s[*i] == b']' { *i += 1; return V::Nothing }
    *i += 1;
    let v = match k.as_str() {
        "list" => { *i += 1; let mut l = vec![]; while s[*i] != b']' { l.push(parse(s, i)); if s[*i] == b',' { *i += 1 } } *i += 1; V::List(l) }
        "map" => { *i += 1; let mut l = vec![]; while s[*i] != b']' { *i += 1; let a = parse(s, i); *i += 1; let b = parse(s, i); *i += 1; l.push((a, b)); if s[*i] == b',' { *i += 1 } } *i += 1; V::Map(l) }
        _ => { let w = word(s, i); match k.as_str() {
            "bool" => V::Bool(w == "true"), "int" => V::Int(w),
            "f64" => V::F64(if w == "nan" { f64::NAN } else { f64::from_bits(u64::from_str_radix(&w, 16).unwrap()) }),
            "f32" => V::F32(if w == "nan" { f32::NAN } else { f32::from_bits(u32::from_str_radix(&w, 16).unwrap()) }),
            "text" => V::Text(String::from_utf8(unhex(&w)).unwrap()), "bytes" => V::Bytes(unhex(&w)), _ => panic!("cannot pass {k}") } }
    };
    *i += 1; v
}
pub fn args(path: &str) -> Vec<V> { let t = std::fs::read(path).unwrap(); let (mut i, mut l) = (1, vec![]); while t[i] != b']' { l.push(parse(&t, &mut i)); if t[i] == b',' { i += 1 } } l }
pub fn write(path: &str, line: &str) { let mut f = std::fs::OpenOptions::new().append(true).create(true).open(path).unwrap(); f.write_all(line.as_bytes()).unwrap(); f.write_all(b"\n").unwrap() }
pub fn finish(path: &str, r: Result<Option<(&str, V)>, Box<dyn std::any::Any + Send>>) {
    match r {
        Ok(Some((k, v))) => write(path, &format!("[\"{k}\",{}]", v.dump())),
        Ok(None) => write(path, "[\"unfit\"]"),
        Err(p) => { let v = match p.downcast_ref::<String>().cloned().or(p.downcast_ref::<&str>().map(|s| s.to_string())) { Some(m) => V::Error("panic".into(), m), None => V::Other("panic without text".into()) }; write(path, &format!("[\"raised\",{}]", v.dump())) }
    }
}
