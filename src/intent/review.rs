//! Hand a finished candidate to a person as a patch, and check what they applied.
//! The project is only read. `git apply` is the person's own step.
use super::*;
use atlas_kernel::{
    agents::proof::{Finished, Verdict},
    recovery::{Saved, save_file},
};
use std::process::Command;

struct Session {
    dir: std::path::PathBuf,
    request: Request,
    finished: Finished,
    card: Value,
    // Keeps the checkpoint locked while it is being judged.
    _store: atlas_kernel::recovery::Store,
}
fn open(dir: &str) -> R<Session> {
    let (dir, request) = session(dir)?;
    if dir.starts_with(&request.root) {
        return Err("session inside the project, move it outside".into());
    }
    let store = crate::checkpoint(dir.join("state").to_str().ok_or("state path")?)?;
    let card = store.result().ok_or("no finished candidate")?["result"].clone();
    if canonical(&request.root)? != request.root || !store.belongs_to(Path::new(&request.root))? {
        return Err("the session belongs to another project".into());
    }
    let finished = Finished::open(request.run, &card)?;
    Ok(Session {
        dir,
        request,
        finished,
        card,
        _store: store,
    })
}
/// Git guesses how much of a path to strip, and user settings can rewrite line endings or
/// blanks. State all of it, so that Git changes exactly the reviewed bytes.
const APPLY: [&str; 6] = [
    "-c",
    "core.autocrlf=false",
    "-c",
    "apply.whitespace=nowarn",
    "apply",
    "-p1",
];
/// The line that applies or undoes a patch. It takes a `Saved`, so none can be shown before
/// the patch is safe from a power cut.
fn command(root: &str, reverse: &str, patch: &Saved) -> R<String> {
    Ok(format!(
        "git -C {} {}{reverse} {}",
        crate::native::quote(Path::new(root))?,
        APPLY.join(" "),
        crate::native::quote(patch.path())?
    ))
}
pub(super) fn review(dir: &str) -> R<u8> {
    let s = open(dir)?;
    let (copy, _) = execution::frozen_project(Path::new(&s.request.root))?;
    match s.finished.rewind(copy.path())? {
        Verdict::NotApplied => {}
        Verdict::Matches => return Err("the candidate is already applied".into()),
        _ => return Err("project changed since the run".into()),
    }
    let files = s.finished.files();
    let read = || -> R<Vec<Vec<u8>>> {
        files
            .iter()
            .map(|f| fs::read(copy.path().join(f)).map_err(io))
            .collect()
    };
    let input = task(&s.request, copy.path())?;
    let before = read()?;
    let tests = s.finished.prove(copy.path(), &input.job)?;
    let patch = patch(&files, &before, &read()?)?;
    // The name itself is replaced, so an existing link is never followed. A refused review
    // keeps an earlier patch, because it may still be needed to reverse the change.
    let saved = save_file(&s.dir, "candidate.patch", &patch)
        .map_err(|e| format!("the patch was not saved, run review again: {e}"))?;
    let findings: Vec<_> = s.card["findings"]
        .as_array()
        .ok_or("missing findings")?
        .iter()
        .map(|f| json!({"role":f[0],"issues":f[1]}))
        .collect();
    let regressions: Vec<_> = input
        .job
        .regions
        .iter()
        .map(|r| json!({"file":format!("scripts/{}", r.file),"source":r.regression}))
        .collect();
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "type":"atlas.review.v1","project":s.request.root,"request":s.request.text,
            "patch":{"path":saved.path(),"sha256":hex(&Id::digest(&patch).0)},"files":files,
            "tests":tests,"findings":findings,"regressions":regressions,
            "apply":command(&s.request.root, "", &saved)?,"undo":command(&s.request.root, " -R", &saved)?,"applied":false
        }))
        .map_err(|_| "encoding")?
    );
    Ok(0)
}
pub(super) fn check(dir: &str) -> R<u8> {
    let s = open(dir)?;
    let (copy, _) = execution::frozen_project(Path::new(&s.request.root))?;
    let verdict = s.finished.rewind(copy.path())?;
    let tests = if matches!(verdict, Verdict::NotApplied | Verdict::Matches) {
        let input = task(&s.request, copy.path())?;
        Some(s.finished.prove(copy.path(), &input.job)?)
    } else {
        None
    };
    println!(
        "{}",
        json!({"type":"atlas.check.v1","project":s.request.root,"verdict":verdict,"files":s.finished.files(),"tests":tests})
    );
    Ok(u8::from(verdict != Verdict::Matches))
}
fn git(dir: &Path) -> Command {
    let mut c = Command::new("/usr/bin/git");
    c.env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("LANG", "C.UTF-8")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_CEILING_DIRECTORIES", "/tmp")
        .current_dir(dir);
    c
}
/// A patch in the traditional format. With the `diff --git` header, `git apply` run below a
/// repository root skips every file and still reports success.
fn patch(files: &[String], before: &[Vec<u8>], after: &[Vec<u8>]) -> R<Vec<u8>> {
    let tmp = tempfile::tempdir_in("/tmp").map_err(io)?;
    let mut out = vec![];
    for ((name, old), new) in files.iter().zip(before).zip(after) {
        for (side, bytes) in [("a", old), ("b", new)] {
            let path = tmp.path().join(side).join(name);
            fs::create_dir_all(path.parent().ok_or("patch path")?).map_err(io)?;
            fs::write(path, bytes).map_err(io)?;
        }
        let diff = git(tmp.path())
            .args([
                "diff",
                "--no-index",
                "--no-prefix",
                "--no-color",
                "--no-ext-diff",
                "--no-textconv",
                "--",
            ])
            .args([format!("a/{name}"), format!("b/{name}")])
            .output()
            .map_err(io)?;
        let start = diff.stdout.windows(5).position(|w| w == b"\n--- ");
        match (diff.status.code(), start) {
            (Some(1), Some(i)) => out.extend_from_slice(&diff.stdout[i + 1..]),
            _ => return Err("patch generation failed".into()),
        }
    }
    // Prove the patch itself, not only the code it came from.
    fs::write(tmp.path().join("patch"), &out).map_err(io)?;
    let applied = git(&tmp.path().join("a"))
        .args(APPLY)
        .arg("../patch")
        .status()
        .map_err(io)?;
    for (name, new) in files.iter().zip(after) {
        if !applied.success() || fs::read(tmp.path().join("a").join(name)).map_err(io)? != *new {
            return Err("patch does not rebuild the candidate".into());
        }
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn patch_survives_awkward_content() {
        let names = ["scripts/a.py".to_string(), "scripts/b.py".to_string()];
        let old = [
            b"x = 1\n--- y\n+++ z\ndiff --git a b".to_vec(),
            "ა\r\nb\x0cc\n".into(),
        ];
        let new = [
            b"x = 2\n--- y\n+++ zz\ndiff --git a b\n".to_vec(),
            "ა\r\nბ\x0cc\n".into(),
        ];
        let text = String::from_utf8(patch(&names, &old, &new).unwrap()).unwrap();
        assert!(text.starts_with("--- a/scripts/a.py\n+++ b/scripts/a.py\n@@ "));
        assert!(!text.lines().any(|l| l.starts_with("diff --git ")));
        // An unchanged or binary file has no patch that rebuilds it.
        assert!(patch(&names[..1], &old[..1], &old[..1]).is_err());
        assert!(patch(&names[..1], &old[..1], &[b"\0".to_vec()]).is_err());
    }
}
