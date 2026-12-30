pub fn dep_fn() -> i64 { 5 }
pub fn price() -> i64 { if cfg!(feature = "fast") { 5 } else { 0 } }
