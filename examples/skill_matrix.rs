//! Read-only NDJSON analysis. No transport, tools or target writes.
use atlas_kernel::skills::{Facts, legacy::Query};
use std::io::{self, BufRead};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let native = std::env::args().nth(1).as_deref() == Some("--native");
    for row in io::stdin().lock().lines() {
        let line = row?;
        if native {
            let (facts, n): (Facts, usize) = serde_json::from_str(&line)?;
            println!("{}", serde_json::to_string(&facts.plan(n))?);
        } else {
            let q: Query = serde_json::from_str(&line)?;
            println!("{}", serde_json::to_string(&q.rows())?);
        }
    }
    Ok(())
}
