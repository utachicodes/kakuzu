use std::path::{Path, PathBuf};

use crate::templates::{GITIGNORE, Template, cargo_toml, readme};

pub fn run(args: &[String]) -> Result<(), String> {
    let mut name: Option<String> = None;
    let mut template = Template::Fullstack;
    let mut force = false;

    for arg in args {
        match arg.as_str() {
            "--api" => template = Template::Api,
            "--fullstack" => template = Template::Fullstack,
            "--force" => force = true,
            "--help" | "-h" => {
                print!("{}", crate::NEW_USAGE);
                return Ok(());
            }
            other if other.starts_with('-') => {
                return Err(format!(
                    "unknown flag '{other}' for 'kakuzu new'\n\n{}",
                    crate::NEW_USAGE
                ));
            }
            other if name.is_none() => name = Some(other.to_string()),
            other => {
                return Err(format!(
                    "unexpected argument '{other}'\n\n{}",
                    crate::NEW_USAGE
                ));
            }
        }
    }

    let name = name.ok_or_else(|| format!("missing project name\n\n{}", crate::NEW_USAGE))?;
    scaffold(&name, template, force)
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) => {
            c.is_ascii_alphabetic()
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        }
        None => false,
    }
}

fn scaffold(name: &str, template: Template, force: bool) -> Result<(), String> {
    let cwd = crate::current_dir()?;
    let (dir, package_name): (PathBuf, String) = if name == "." {
        let base = cwd
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !valid_name(&base) {
            return Err(format!(
                "directory name '{base}' is not a valid package name; \
                 name the project with kakuzu new <name> instead"
            ));
        }
        (cwd.clone(), base)
    } else {
        if name.contains('/') || name.contains('\\') || name == ".." {
            return Err(format!(
                "invalid project name '{name}': expected a single directory name like 'my-app'"
            ));
        }
        if !valid_name(name) {
            return Err(format!(
                "invalid project name '{name}': use letters, digits, '-' and '_', starting with a letter"
            ));
        }
        (cwd.join(name), name.to_string())
    };

    if dir.exists()
        && !force
        && std::fs::read_dir(&dir)
            .map(|mut entries| entries.next().is_some())
            .unwrap_or(false)
    {
        return Err(format!(
            "{} already exists and is not empty (pass --force to scaffold into it anyway)",
            dir.display()
        ));
    }

    let src = dir.join("src");
    std::fs::create_dir_all(&src).map_err(|e| format!("cannot create {}: {e}", src.display()))?;

    let main_rs = match template {
        Template::Api => crate::templates::API_MAIN,
        Template::Fullstack => crate::templates::FULLSTACK_MAIN,
    };
    write_file(&dir.join("Cargo.toml"), &cargo_toml(&package_name))?;
    write_file(&src.join("main.rs"), main_rs)?;
    write_file(&dir.join("README.md"), &readme(&package_name, template))?;
    write_file(&dir.join(".gitignore"), GITIGNORE)?;

    println!("Created {package_name} in {}", dir.display());
    println!();
    println!("Next steps:");
    if name != "." {
        println!("  cd {package_name}");
    }
    println!("  cargo run");
    match template {
        Template::Api => println!("  (then curl http://localhost:3000/)"),
        Template::Fullstack => println!("  (then open http://localhost:3000/)"),
    }
    Ok(())
}

fn write_file(path: &Path, contents: &str) -> Result<(), String> {
    std::fs::write(path, contents).map_err(|e| format!("cannot write {}: {e}", path.display()))
}
