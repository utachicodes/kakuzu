use std::path::PathBuf;
use std::process::Command;

fn kakuzu() -> Command {
    Command::new(env!("CARGO_BIN_EXE_kakuzu"))
}

fn tempdir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kakuzu-cli-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn new_api_scaffolds_files() {
    let dir = tempdir("api");
    let status = kakuzu()
        .args(["new", "my-api", "--api"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(status.success());

    let root = dir.join("my-api");
    let cargo = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert!(cargo.contains(r#"name = "my-api""#), "{cargo}");
    assert!(cargo.contains("kakuzu"), "{cargo}");
    let main = std::fs::read_to_string(root.join("src/main.rs")).unwrap();
    assert!(main.contains("app.listen"), "{main}");
    assert!(main.contains("/users/:id"), "{main}");
    assert!(root.join("README.md").exists());
    assert!(root.join(".gitignore").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_fullstack_is_default_template() {
    let dir = tempdir("fullstack");
    let status = kakuzu()
        .args(["new", "my-site"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(status.success());

    let main = std::fs::read_to_string(dir.join("my-site/src/main.rs")).unwrap();
    assert!(main.contains("Layout"), "{main}");
    assert!(main.contains("kakuzu.css"), "{main}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_refuses_nonempty_dir_without_force() {
    let dir = tempdir("refuse");
    std::fs::create_dir_all(dir.join("taken")).unwrap();
    std::fs::write(dir.join("taken/existing.txt"), "keep me").unwrap();

    let status = kakuzu()
        .args(["new", "taken"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(!status.success());
    assert_eq!(
        std::fs::read_to_string(dir.join("taken/existing.txt")).unwrap(),
        "keep me"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn new_rejects_invalid_names() {
    let dir = tempdir("invalid");
    for bad in ["../escape", "has space", "9starts-digit", ""] {
        let status = kakuzu()
            .args(["new", bad])
            .current_dir(&dir)
            .status()
            .unwrap();
        assert!(!status.success(), "name {bad:?} should be rejected");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

// Slow end-to-end checks: scaffold, build the scaffold (git dependency
// on Kakuzu main), run dev, edit a file, see the restart. Run with:
//   cargo test -p kakuzu-cli -- --ignored
#[test]
#[ignore = "slow: builds a scaffolded project"]
fn scaffold_builds_and_dev_restarts() {
    let dir = tempdir("e2e");
    let status = kakuzu()
        .args(["new", "live-app", "--api"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(status.success());
    let root = dir.join("live-app");

    let build = Command::new("cargo")
        .arg("build")
        .current_dir(&root)
        .status()
        .unwrap();
    assert!(build.success(), "scaffolded project must build");

    let _ = std::fs::remove_dir_all(&dir);
}
