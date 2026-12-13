mod build;
mod dev;
mod new;
mod templates;

use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "\
kakuzu - the Kakuzu CLI

Usage:
  kakuzu new <name> [--api | --fullstack] [--force]
  kakuzu dev [--port <n>]
  kakuzu build [--debug]
  kakuzu help

Commands:
  new     Scaffold a new Kakuzu project (default template: fullstack)
  dev     Build, run, and restart on file changes (see README of your
          project; the app reads $PORT, default 3000)
  build   Build a release binary and copy it plus assets/ to dist/
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    if matches!(args.get(1).map(|s| s.as_str()), Some("--help" | "-h")) {
        print!("{USAGE}");
        return Ok(());
    }
    match args.first().map(|s| s.as_str()) {
        Some("new") => new::run(&args[1..]),
        Some("dev") => dev::run(&args[1..]),
        Some("build") => build::run(&args[1..]),
        Some("help" | "--help" | "-h") | None => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command '{other}'\n\n{USAGE}")),
    }
}

/// Read the package (or first bin section) name from a Cargo.toml without
/// a TOML dependency. Good enough for the manifests this CLI creates
/// and for typical single-binary projects.
pub(crate) fn bin_name(manifest_dir: &Path) -> Result<String, String> {
    let manifest = manifest_dir.join("Cargo.toml");
    let text = std::fs::read_to_string(&manifest)
        .map_err(|e| format!("cannot read {}: {e}", manifest.display()))?;

    let mut in_bin_section = false;
    let mut package_name: Option<String> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_bin_section = line.starts_with("[[bin]]");
            continue;
        }
        if let Some(rest) = line.strip_prefix("name") {
            let rest = rest.trim_start();
            if let Some(rest) = rest.strip_prefix('=') {
                let value = rest.trim().trim_matches('"');
                if in_bin_section {
                    return Ok(value.to_string());
                }
                if package_name.is_none() {
                    package_name = Some(value.to_string());
                }
            }
        }
    }
    package_name.ok_or_else(|| format!("no package name found in {}", manifest.display()))
}

/// Find the Cargo target directory: `$CARGO_TARGET_DIR` if set,
/// else walk up to a workspace root Cargo.toml, else project/target.
pub(crate) fn target_dir(project_dir: &Path) -> std::path::PathBuf {
    if let Ok(env_target) = std::env::var("CARGO_TARGET_DIR")
        && !env_target.is_empty()
    {
        let p = std::path::PathBuf::from(&env_target);
        return if p.is_absolute() {
            p
        } else {
            project_dir.join(p)
        };
    }
    let mut dir = Some(project_dir);
    while let Some(d) = dir {
        let manifest = d.join("Cargo.toml");
        if let Ok(text) = std::fs::read_to_string(&manifest)
            && text.contains("[workspace]")
        {
            return d.join("target");
        }
        dir = d.parent();
    }
    project_dir.join("target")
}

pub(crate) fn cargo_bin() -> String {
    std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string())
}

pub(crate) fn current_dir() -> Result<std::path::PathBuf, String> {
    std::env::current_dir().map_err(|e| format!("cannot read current directory: {e}"))
}

pub(crate) fn require_project(dir: &Path) -> Result<(), String> {
    if dir.join("Cargo.toml").exists() {
        Ok(())
    } else {
        Err(format!(
            "no Cargo.toml in {} - run inside a Cargo project",
            dir.display()
        ))
    }
}

pub(crate) fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} {}", UNITS[unit])
    } else {
        format!("{size:.1} {}", UNITS[unit])
    }
}
