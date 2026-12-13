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
                    .ok_or_else(|| "--port needs a value".to_string())?;
                port = Some(
                    value
                        .parse()
                        .map_err(|_| format!("invalid port '{value}'"))?,
                );
                i += 2;
            }
            other => return Err(format!("unknown argument '{other}' for kakuzu dev")),
        }
    }

    let dir = crate::current_dir()?;
    crate::require_project(&dir)?;
    let bin = crate::bin_name(&dir)?;
    let target = crate::target_dir(&dir);
    let binary = target.join("debug").join(&bin);
    let port = port.unwrap_or(3000);

    let mut child: Option<Child> = build_and_run(&dir, &binary, port);
    let mut snap = snapshot(&dir);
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

        let now = snapshot(&dir);
        if now != snap {
            eprintln!("kakuzu dev: change detected, rebuilding");
            if let Some(mut old) = child.take() {
                let _ = old.kill();
                let _ = old.wait();
            }
            child = build_and_run(&dir, &binary, port);
            snap = snapshot(&dir);
        }
    }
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
    if let Ok(meta) = std::fs::metadata(dir.join("Cargo.toml")) {
        out.insert(dir.join("Cargo.toml"), (meta.len(), meta.modified().ok()));
    }
    out
}

fn collect(path: &Path, out: &mut Snapshot) {
    let Ok(entries) = std::fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs")
            && let Ok(meta) = std::fs::metadata(&p)
        {
            out.insert(p, (meta.len(), meta.modified().ok()));
        }
    }
}
