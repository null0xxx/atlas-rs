//! One private generation per directory. Records contain local indices only.
use super::{Unit, directory, graph::Graph, open};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read, Write},
    os::unix::{fs::MetadataExt, io::AsRawFd},
    path::{Path, PathBuf},
};
const LIMIT: usize = 32 * 1024 * 1024;
const FILE: &str = "atlas-facts-v1";
const STAGING: &str = ".atlas-facts-v1.next";
type Key = [u8; 32];
#[derive(Serialize, Default)]
pub(super) struct Stats {
    pub reused: usize,
    pub parsed: usize,
    pub uncached: usize,
}
pub(super) struct Cache {
    // Drop the temporary path before its /proc/self/fd parent closes.
    next: tempfile::NamedTempFile,
    dir: File,
    base: PathBuf,
    schema: Key,
    old: BTreeMap<Key, Vec<u8>>,
    written: usize,
    pub stats: Stats,
}
impl Cache {
    pub fn start(root: &Path, path: &Path) -> io::Result<Self> {
        let dir = directory(path)?;
        let meta = dir.metadata()?;
        let base = PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()));
        if meta.uid() != rustix::process::geteuid().as_raw()
            || meta.mode() & 0o077 != 0
            || base.canonicalize()?.starts_with(root.canonicalize()?)
        {
            return Err(io::Error::other(
                "cache must be a private directory outside project (0700)",
            ));
        }
        dir.lock()?;
        let mut old = BTreeMap::new();
        // The directory lock covers both the reserved staging path and publication.
        if private_file(&dir, STAGING)?.is_some() {
            std::fs::remove_file(base.join(STAGING))?;
        }
        if let Some(f) = private_file(&dir, FILE)? {
            let meta = f.metadata()?;
            if meta.len() <= LIMIT as u64 {
                let mut remaining = meta.len() as usize;
                let mut input = std::io::BufReader::new(f);
                while remaining >= 68 && old.len() < 12000 {
                    let mut head = [0; 68];
                    if input.read_exact(&mut head).is_err() {
                        break;
                    }
                    let len = u32::from_le_bytes(head[64..].try_into().unwrap()) as usize;
                    if len > remaining - 68 {
                        break;
                    }
                    let mut data = vec![0; len];
                    if input.read_exact(&mut data).is_err() {
                        break;
                    }
                    let key: Key = head[..32].try_into().unwrap();
                    if checksum(key, &data) == head[32..64] {
                        old.insert(key, data);
                    }
                    remaining -= 68 + len;
                }
            }
        }
        let schema = Sha256::new()
            .chain_update(b"atlas-facts-v1")
            .chain_update(include_bytes!("../../Cargo.lock"))
            .chain_update(include_bytes!("graph.rs"))
            .chain_update(include_bytes!("syntax.rs"))
            .chain_update(include_bytes!("mod.rs"))
            .finalize()
            .into();
        let next = tempfile::Builder::new()
            .prefix(STAGING)
            .rand_bytes(0)
            .tempfile_in(&base)?;
        Ok(Self {
            dir,
            base,
            old,
            schema,
            next,
            written: 0,
            stats: Stats::default(),
        })
    }
    fn key(&self, u: &Unit) -> Key {
        Sha256::new()
            .chain_update(self.schema)
            .chain_update(&u.sha256)
            .chain_update(&u.path)
            .finalize()
            .into()
    }
    pub fn lookup(&mut self, u: &Unit) -> Option<Graph> {
        let key = self.key(u);
        let raw = self.old.remove(&key)?;
        let g: Graph = serde_json::from_slice(&raw).ok()?;
        if !g.valid(u) {
            return None;
        }
        self.stats.reused += 1;
        Some(g)
    }
    pub fn record(&mut self, u: &Unit, g: &Graph) -> io::Result<()> {
        let data = serde_json::to_vec(g)?;
        if self.written + 68 + data.len() > LIMIT {
            self.stats.uncached += 1;
            return Ok(());
        }
        let key = self.key(u);
        self.next.write_all(&key)?;
        self.next.write_all(&checksum(key, &data))?;
        self.next.write_all(&(data.len() as u32).to_le_bytes())?;
        self.next.write_all(&data)?;
        self.written += 68 + data.len();
        Ok(())
    }
    pub fn publish(self) -> io::Result<Stats> {
        self.next.as_file().sync_all()?;
        self.next.persist(self.base.join(FILE))?;
        self.dir.sync_all()?;
        Ok(self.stats)
    }
}
fn checksum(key: Key, data: &[u8]) -> Key {
    Sha256::new()
        .chain_update(key)
        .chain_update(data)
        .finalize()
        .into()
}

fn private_file(dir: &File, name: &str) -> io::Result<Option<File>> {
    let f = match open(dir, name) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let meta = f.metadata()?;
    if !meta.is_file()
        || meta.nlink() != 1
        || meta.uid() != rustix::process::geteuid().as_raw()
        || meta.mode() & 0o077 != 0
    {
        return Err(io::Error::other("unsafe cache file"));
    }
    Ok(Some(f))
}
