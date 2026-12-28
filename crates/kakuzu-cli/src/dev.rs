use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime};

type Snapshot = BTreeMap<PathBuf, (u64, Option<SystemTime>)>;

pub fn run(args: &[String]) -> Result<(), String> {
    let mut port: Option<u16> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--port" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "--port needs a value, for example: --port 3000".to_string())?;
                port = Some(value.parse().map_err(|_| {
                    format!("invalid port '{value}' (expected a number like 3000)")
                })?);
                i += 2;
            }
            "--help" | "-h" => {
                print!("{}", crate::DEV_USAGE);
                return Ok(());
            }
            other => {
                return Err(format!(
                    "unknown argument '{other}' for 'kakuzu dev'\n\n{}",
                    crate::DEV_USAGE
                ));
            }
        }
    }

    let dir = crate::current_dir()?;
    crate::require_project(&dir)?;
    let bin = crate::bin_name(&dir)?;
    let target = crate::target_dir(&dir);
    let binary = target.join("debug").join(&bin);
    let port = port.unwrap_or(3000);

    // Snapshot before building: a file saved during the build must differ
    // from this snapshot so it triggers another rebuild.
    let mut snap = snapshot(&dir);
    let mut child: Option<Child> = build_and_run(&dir, &binary, port);
    println!("kakuzu dev: watching for changes (app on http://localhost:{port})");

    loop {
        std::thread::sleep(Duration::from_millis(250));

        let exited_status = match child.as_mut() {
            Some(running) => running.try_wait().ok().flatten(),
            None => None,
        };
        if let Some(status) = exited_status {
            eprintln!("kakuzu dev: server exited ({status}); waiting for changes");
            child = None;
        }

        let mut rebuilt = None;
        if poll_changes(
            &mut snap,
            || snapshot(&dir),
            || {
                eprintln!("kakuzu dev: change detected, rebuilding");
                if let Some(mut old) = child.take() {
                    let _ = old.kill();
                    let _ = old.wait();
                }
                rebuilt = Some(build_and_run(&dir, &binary, port));
            },
        ) {
            child = rebuilt.flatten();
        }
    }
}

/// Compare a fresh snapshot with `snap`; on a difference, run `rebuild` and
/// keep the snapshot taken *before* it. Edits saved while `rebuild` runs are
/// then not in `snap`, so the next poll sees them. Returns whether it rebuilt.
fn poll_changes<S: PartialEq>(
    snap: &mut S,
    take: impl FnOnce() -> S,
    rebuild: impl FnOnce(),
) -> bool {
    let before = take();
    if before == *snap {
        return false;
    }
    rebuild();
    *snap = before;
    true
}

fn build_and_run(dir: &Path, binary: &Path, port: u16) -> Option<Child> {
    let status = Command::new(crate::cargo_bin())
        .arg("build")
        .current_dir(dir)
        .status();
    match status {
        Ok(s) if s.success() => {}
        Ok(s) => {
            eprintln!("kakuzu dev: build failed ({s}); fix the error and save to retry");
            return None;
        }
        Err(e) => {
            eprintln!("kakuzu dev: cannot run cargo: {e}");
            return None;
        }
    }
    match Command::new(binary)
        .current_dir(dir)
        .env("PORT", port.to_string())
        .stdin(Stdio::null())
        .spawn()
    {
        Ok(child) => Some(child),
        Err(e) => {
            eprintln!("kakuzu dev: cannot run {}: {e}", binary.display());
            None
        }
    }
}

fn snapshot(dir: &Path) -> Snapshot {
    let mut out = Snapshot::new();
    let src = dir.join("src");
    collect(&src, &mut out);
    for name in ["Cargo.toml", "Cargo.lock", "build.rs"] {
        if let Ok(meta) = std::fs::metadata(dir.join(name)) {
            out.insert(dir.join(name), (meta.len(), meta.modified().ok()));
        }
    }
    out
}

fn collect(path: &Path, out: &mut Snapshot) {
    let Ok(entries) = std::fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        // `file_type` does not follow symlinks: a symlinked directory is
        // skipped, so a link loop cannot recurse forever.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs")
            && let Ok(meta) = std::fs::metadata(&p)
        {
            out.insert(p, (meta.len(), meta.modified().ok()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_during_rebuild_triggers_another_rebuild() {
        let mut snap = 1;
        // Disk changes to 2: poll sees it, and the "build" runs while the
        // user saves again (disk becomes 3).
        let disk = std::cell::Cell::new(2);
        let rebuilt = poll_changes(&mut snap, || disk.get(), || disk.set(3));
        assert!(rebuilt);
        // The saved snapshot is the pre-build one, so the 3 is still news.
        let rebuilt_again = poll_changes(&mut snap, || disk.get(), || {});
        assert!(rebuilt_again, "edit made during the build was lost");
        assert_eq!(snap, 3);
        assert!(!poll_changes(&mut snap, || disk.get(), || {}));
    }

    #[cfg(unix)]
    #[test]
    fn collect_skips_symlink_loops_and_sees_build_inputs() {
        let dir = std::env::temp_dir().join(format!("kakuzu-dev-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src/sub")).unwrap();
        std::fs::write(dir.join("src/main.rs"), "fn main() {}").unwrap();
        std::fs::write(dir.join("Cargo.toml"), "").unwrap();
        std::fs::write(dir.join("Cargo.lock"), "").unwrap();
        std::fs::write(dir.join("build.rs"), "").unwrap();
        std::os::unix::fs::symlink(dir.join("src"), dir.join("src/sub/loop")).unwrap();
        let snap = snapshot(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(snap.len(), 4, "{snap:?}");
    }
}
