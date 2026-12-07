use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;

#[test]
fn new_creates_a_project() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("Show.reflesh");
    Command::cargo_bin("reflesh")
        .unwrap()
        .args(["new", root.to_str().unwrap(), "--name", "Show"])
        .assert()
        .success();
    assert!(root.join("project.json").is_file());
}

#[test]
fn add_instance_and_cue_persist() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("Show.reflesh");
    let r = root.to_str().unwrap();
    Command::cargo_bin("reflesh")
        .unwrap()
        .args(["new", r, "--name", "Show"])
        .assert()
        .success();
    let out = Command::cargo_bin("reflesh")
        .unwrap()
        .args(["add-instance", r, "--name", "Ouverture"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    let id = stdout.trim().rsplit(' ').next().unwrap().to_string();
    Command::cargo_bin("reflesh")
        .unwrap()
        .args(["add-cue", r, "--instance", &id, "--name", "Bienvenue"])
        .assert()
        .success();
    Command::cargo_bin("reflesh")
        .unwrap()
        .args(["info", r])
        .assert()
        .success()
        .stdout(predicate::str::contains("cues: 1"));
}

#[test]
fn add_asset_copies_the_file() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("Show.reflesh");
    let r = root.to_str().unwrap();
    let src = dir.path().join("clip.mp4");
    std::fs::write(&src, b"fake video").unwrap();
    Command::cargo_bin("reflesh")
        .unwrap()
        .args(["new", r, "--name", "Show"])
        .assert()
        .success();
    Command::cargo_bin("reflesh")
        .unwrap()
        .args(["add-asset", r, "--file", src.to_str().unwrap()])
        .assert()
        .success();
    let assets = std::fs::read_dir(root.join("assets")).unwrap().count();
    assert_eq!(assets, 1);
}

#[test]
fn validate_fails_on_missing_asset() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("Show.reflesh");
    let r = root.to_str().unwrap();
    let src = dir.path().join("clip.mp4");
    std::fs::write(&src, b"x").unwrap();
    Command::cargo_bin("reflesh")
        .unwrap()
        .args(["new", r, "--name", "Show"])
        .assert()
        .success();
    Command::cargo_bin("reflesh")
        .unwrap()
        .args(["add-asset", r, "--file", src.to_str().unwrap()])
        .assert()
        .success();
    let entry = std::fs::read_dir(root.join("assets"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    std::fs::remove_file(entry.path()).unwrap();
    Command::cargo_bin("reflesh")
        .unwrap()
        .args(["validate", r])
        .assert()
        .failure()
        .stderr(predicate::str::contains("manquant"));
}
