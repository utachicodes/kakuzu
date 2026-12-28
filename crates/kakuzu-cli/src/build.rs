use std::path::{Path, PathBuf};
use std::process::Command;

pub fn run(args: &[String]) -> Result<(), String> {
    let mut release = true;
    for arg in args {
        match arg.as_str() {
            "--debug" => release = false,
            "--release" => release = true,
            "--help" | "-h" => {
                print!("{}", crate::BUILD_USAGE);
                return Ok(());
            }
            other => {
                return Err(format!(
                    "unknown argument '{other}' for 'kakuzu build'\n\n{}",
                    crate::BUILD_USAGE
                ));
            }
        }
    }

    let dir = crate::current_dir()?;
    crate::require_project(&dir)?;
    let bin = crate::bin_name(&dir)?;
    let target = crate::target_dir(&dir);
    let profile = if release { "release" } else { "debug" };

    let mut cmd = Command::new(crate::cargo_bin());
    cmd.arg("build").current_dir(&dir);
    if release {
        cmd.arg("--release");
    }
    let status = cmd.status().map_err(|e| format!("cannot run cargo: {e}"))?;
    if !status.success() {
        return Err(format!("cargo build failed ({status})"));
    }

    let built = target.join(profile).join(&bin);
    if !built.exists() {
        return Err(format!(
            "built binary not found at {} (is [[bin]] name = \"{bin}\" set?)",
            built.display()
        ));
    }

    let dist = dir.join("dist");
    std::fs::create_dir_all(&dist).map_err(|e| format!("cannot create {}: {e}", dist.display()))?;
    let dest = dist.join(&bin);
    std::fs::copy(&built, &dest)
        .map_err(|e| format!("cannot copy {} to {}: {e}", built.display(), dest.display()))?;

    let mut asset_bytes: u64 = 0;
    let assets = dir.join("assets");
    if assets.is_dir() {
        asset_bytes = copy_dir(&assets, &dist.join("assets"))?;
    }

    let bin_size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    println!("Built {}", dest.display());
    println!("  binary: {}", crate::human_size(bin_size));
    if asset_bytes > 0 {
        println!(
            "  assets: {} ({} files copied)",
            crate::human_size(asset_bytes),
            count_files(&dist.join("assets"))
        );
    }
    println!("Run it with: ./dist/{bin}");
    println!("  listens on $PORT (default 3000) for scaffolded apps");
    Ok(())
}

fn copy_dir(src: &Path, dst: &Path) -> Result<u64, String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("cannot create {}: {e}", dst.display()))?;
    let mut total: u64 = 0;
    for entry in std::fs::read_dir(src)
        .map_err(|e| format!("cannot read {}: {e}", src.display()))?
        .flatten()
    {
        let p = entry.path();
        let d = dst.join(entry.file_name());
        if p.is_dir() {
            total += copy_dir(&p, &d)?;
        } else {
            total += std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            std::fs::copy(&p, &d).map_err(|e| format!("cannot copy {}: {e}", p.display()))?;
        }
    }
    Ok(total)
}

fn count_files(dir: &Path) -> usize {
    fn walk(p: &Path) -> usize {
        let Ok(entries) = std::fs::read_dir(p) else {
            return 0;
        };
        entries
            .flatten()
            .map(|e| {
                let path: PathBuf = e.path();
                if path.is_dir() { walk(&path) } else { 1 }
            })
            .sum()
    }
    walk(dir)
}
