mod build;
mod dev;
mod new;
mod templates;

use std::path::Path;
use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "\
kakuzu - the Kakuzu CLI

Usage:
  kakuzu <command> [options]

Commands:
  new     Scaffold a new Kakuzu project
  dev     Build, run, and restart on file changes
  build   Build a release binary into dist/

Options:
  -h, --help       Show this help
  -V, --version    Show version

Run 'kakuzu help <command>' for command details.
";

pub(crate) const NEW_USAGE: &str = "\
Usage:
  kakuzu new <name> [--api | --fullstack] [--force]

Scaffold a new Kakuzu project in a new directory named <name>.
Use '.' to scaffold into the current (empty) directory.

Templates:
  --fullstack   Pages, components, forms, and an API (default)
  --api         JSON API only

Options:
  --force       Scaffold even if the target directory is not empty
  -h, --help    Show this help
";

pub(crate) const DEV_USAGE: &str = "\
Usage:
  kakuzu dev [--port <n>]

Build the current Cargo project, run its binary, and restart it when
source files change. Run this inside a Kakuzu project (a directory
with a Cargo.toml).

Watches:
  src/**/*.rs, Cargo.toml, Cargo.lock, build.rs

Options:
  --port <n>    Port to pass as $PORT to the app (default: 3000)
  -h, --help    Show this help
";

pub(crate) const BUILD_USAGE: &str = "\
Usage:
  kakuzu build [--debug]

Build the current Cargo project and copy the binary (and assets/, if
present) into dist/. Run this inside a Kakuzu project.

Options:
  --debug       Build the debug profile instead of release
  --release     Build the release profile (default)
  -h, --help    Show this help
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            if !msg.contains("Usage:") {
                eprintln!("Run 'kakuzu --help' for usage.");
            }
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(|s| s.as_str()) {
        Some("new") => new::run(&args[1..]),
        Some("dev") => dev::run(&args[1..]),
        Some("build") => build::run(&args[1..]),
        Some("help") => match args.get(1).map(|s| s.as_str()) {
            Some("new") => {
                print!("{NEW_USAGE}");
                Ok(())
            }
            Some("dev") => {
                print!("{DEV_USAGE}");
                Ok(())
            }
            Some("build") => {
                print!("{BUILD_USAGE}");
                Ok(())
            }
            Some(other) => Err(format!("unknown command '{other}'")),
            None => {
                print!("{USAGE}");
                Ok(())
            }
        },
        Some("--help" | "-h") | None => {
            print!("{USAGE}");
            Ok(())
        }
        Some("--version" | "-V") => {
            println!("kakuzu {VERSION}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command '{other}'")),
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
