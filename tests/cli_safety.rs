use assert_cmd::prelude::*;
use predicates::prelude::*;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use std::process::Command;

fn cli() -> Command {
    Command::new(assert_cmd::cargo::cargo_bin!("hash-folderoo"))
}

fn make_dir(parent: &Path, name: &str) -> std::path::PathBuf {
    let path = parent.join(name);
    fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn independent_directory_roots_share_a_relative_namespace() {
    let temp = tempfile::tempdir().unwrap();
    let source = make_dir(temp.path(), "source");
    let target = make_dir(temp.path(), "target");
    fs::write(source.join("same.txt"), "shared").unwrap();
    fs::write(target.join("same.txt"), "shared").unwrap();
    fs::write(source.join("a.txt"), "same-content").unwrap();
    fs::write(source.join("b.txt"), "same-content").unwrap();
    fs::write(target.join("c.txt"), "same-content").unwrap();
    let output = cli()
        .arg("compare")
        .arg("--source")
        .arg(&source)
        .arg("--target")
        .arg(&target)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let result: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(result["identical"][0]["path"], "same.txt");
    assert_eq!(result["moved"][0][0]["path"], "a.txt");
    assert_eq!(result["missing"][0]["path"], "b.txt");
    assert_eq!(result["moved"].as_array().unwrap().len(), 1);
}

#[test]
fn conflicting_dry_run_and_execute_refuses_before_writing() {
    let temp = tempfile::tempdir().unwrap();
    let source = make_dir(temp.path(), "source");
    let target = make_dir(temp.path(), "target");
    fs::write(source.join("file.txt"), "fresh").unwrap();
    fs::write(target.join("file.txt"), "original").unwrap();
    cli()
        .arg("copydiff")
        .arg("--source")
        .arg(&source)
        .arg("--target")
        .arg(&target)
        .args(["--execute", "--dry-run", "--conflict", "overwrite"])
        .assert()
        .failure();
    assert_eq!(
        fs::read_to_string(target.join("file.txt")).unwrap(),
        "original"
    );
}

#[test]
fn saved_copy_plan_is_bound_to_roots_not_working_directory() {
    let temp = tempfile::tempdir().unwrap();
    // Saved plans must use the real temporary path, not macOS's /var alias.
    let root = temp.path().canonicalize().unwrap();
    let source = make_dir(&root, "source");
    let target = make_dir(&root, "target");
    let cwd = make_dir(&root, "cwd");
    fs::write(source.join("change.txt"), "fresh").unwrap();
    fs::write(source.join("new.txt"), "new").unwrap();
    fs::write(target.join("change.txt"), "original").unwrap();
    fs::write(cwd.join("change.txt"), "do not touch").unwrap();
    let plan = root.join("plan.json");
    let make_plan = || {
        let mut command = cli();
        command
            .current_dir(&cwd)
            .arg("copydiff")
            .arg("--source")
            .arg(&source)
            .arg("--target")
            .arg(&target)
            .arg("--dry-run")
            .arg("--save-plan")
            .arg(&plan);
        command
    };
    make_plan().assert().success();
    let plan_before = fs::read(&plan).unwrap();
    make_plan().assert().failure();
    assert_eq!(plan_before, fs::read(&plan).unwrap());

    cli()
        .current_dir(&cwd)
        .arg("copydiff")
        .arg("--plan")
        .arg(&plan)
        .args(["--execute", "--resume"])
        .assert()
        .success();
    assert_eq!(fs::read_to_string(target.join("new.txt")).unwrap(), "new");
    assert_eq!(
        fs::read_to_string(target.join("change.txt")).unwrap(),
        "original"
    );

    cli()
        .current_dir(&cwd)
        .arg("copydiff")
        .arg("--plan")
        .arg(&plan)
        .args(["--execute", "--resume", "--conflict", "overwrite"])
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(target.join("change.txt")).unwrap(),
        "fresh"
    );
    assert_eq!(
        fs::read_to_string(cwd.join("change.txt")).unwrap(),
        "do not touch"
    );
}

#[test]
fn conflicting_or_unrooted_copy_does_not_touch_the_paths() {
    let temp = tempfile::tempdir().unwrap();
    let source = make_dir(temp.path(), "source");
    let target = make_dir(temp.path(), "target");
    let foreign = temp.path().join("foreign.txt");
    fs::write(&foreign, "leave me").unwrap();
    fs::write(source.join("file.txt"), "replacement").unwrap();
    let plan = temp.path().join("plan.json");
    fs::write(&plan, serde_json::to_vec(&json!({
        "meta":{"version":1,"generated_at":"now","source_root":source.canonicalize().unwrap(),"target_root":target.canonicalize().unwrap()},
        "ops":[
            {"op":"copy","src":"file.txt","dst":"valid.txt"},
            {"op":"copy","src":"file.txt","dst":"../foreign.txt"}
        ]
    })).unwrap()).unwrap();
    cli()
        .arg("copydiff")
        .arg("--plan")
        .arg(&plan)
        .args(["--execute", "--conflict", "overwrite"])
        .assert()
        .failure();
    assert_eq!(fs::read_to_string(&foreign).unwrap(), "leave me");
    assert!(!target.join("valid.txt").exists());
    fs::write(
        &plan,
        br#"{"ops":[{"op":"copy","src":"foreign.txt","dst":"new.txt"}]}"#,
    )
    .unwrap();
    cli()
        .current_dir(temp.path())
        .arg("copydiff")
        .arg("--plan")
        .arg(&plan)
        .arg("--execute")
        .assert()
        .failure();
    assert!(!temp.path().join("new.txt").exists());
}

#[test]
fn cleanup_anchors_root_and_skips_an_excluded_subtree() {
    let temp = tempfile::tempdir().unwrap();
    let root = make_dir(temp.path(), "root");
    let protected = make_dir(&root, "exclude/subdir");
    let disposable = make_dir(&root, "remove/leaf");
    cli()
        .arg("removempty")
        .arg("--path")
        .arg(&root)
        .args(["--exclude", "exclude", "--dry-run"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Would remove").and(predicate::str::contains("exclude").not()),
        );
    assert!(disposable.exists());
    cli()
        .arg("removempty")
        .arg("--path")
        .arg(&root)
        .args(["--exclude", "exclude"])
        .assert()
        .success();
    assert!(protected.exists());
    assert!(!root.join("remove").exists());
    let empty_root = make_dir(temp.path(), "empty-root");
    cli()
        .arg("removempty")
        .arg("--path")
        .arg(&empty_root)
        .assert()
        .success();
    assert!(empty_root.is_dir());
}

#[test]
fn rejects_duplicate_or_escaping_rename_before_any_changes() {
    let temp = tempfile::tempdir().unwrap();
    let root = make_dir(temp.path(), "root");
    let mapping = temp.path().join("map.csv");
    let foreign = temp.path().join("foreign.txt");
    fs::write(&foreign, "outside").unwrap();
    fs::write(root.join("a.txt"), "a").unwrap();
    fs::write(root.join("b.txt"), "b").unwrap();
    for data in [
        "a.txt,c.txt\nb.txt,c.txt\n",
        "a.txt,c.txt\n../foreign.txt,d.txt\n",
    ] {
        fs::write(&mapping, data).unwrap();
        cli()
            .arg("renamer")
            .arg("--path")
            .arg(&root)
            .arg("--map")
            .arg(&mapping)
            .assert()
            .failure();
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "a");
        assert_eq!(fs::read_to_string(root.join("b.txt")).unwrap(), "b");
        assert_eq!(fs::read_to_string(&foreign).unwrap(), "outside");
        assert!(!root.join("c.txt").exists());
    }
}

#[test]
fn hashmap_missing_root_cannot_replace_output_or_existing_tempfile() {
    let temp = tempfile::tempdir().unwrap();
    let valid = make_dir(temp.path(), "source");
    let output = temp.path().join("map.json");
    let temp_owned_by_user = temp.path().join(".map.json.tmp");
    fs::write(&output, "existing").unwrap();
    fs::write(&temp_owned_by_user, "another process owns this").unwrap();
    cli()
        .arg("hashmap")
        .arg("--path")
        .arg(temp.path().join("missing"))
        .arg("--output")
        .arg(&output)
        .assert()
        .failure();
    assert_eq!(fs::read_to_string(&output).unwrap(), "existing");
    cli()
        .arg("hashmap")
        .arg("--path")
        .arg(&valid)
        .arg("--output")
        .arg(&output)
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(&temp_owned_by_user).unwrap(),
        "another process owns this"
    );
    let map: Value = serde_json::from_str(&fs::read_to_string(output).unwrap()).unwrap();
    assert_eq!(map["entries"].as_array().unwrap().len(), 0);
}

#[cfg(unix)]
#[test]
fn mutation_commands_do_not_follow_destination_or_directory_links() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let source = make_dir(temp.path(), "source");
    let target = make_dir(temp.path(), "target");
    let outside = make_dir(temp.path(), "outside");
    let outside_empty = make_dir(&outside, "empty");
    let foreign = outside.join("data.txt");
    fs::write(&foreign, "keep content").unwrap();
    fs::write(source.join("file.txt"), "replacement").unwrap();
    symlink(&foreign, target.join("file.txt")).unwrap();
    symlink(&outside, target.join("outside-link")).unwrap();

    cli()
        .arg("copydiff")
        .arg("--source")
        .arg(&source)
        .arg("--target")
        .arg(&target)
        .args(["--execute", "--conflict", "overwrite"])
        .assert()
        .failure();
    assert_eq!(fs::read_to_string(&foreign).unwrap(), "keep content");
    cli()
        .arg("removempty")
        .arg("--path")
        .arg(&target)
        .assert()
        .success();
    assert!(outside_empty.is_dir());
    assert!(target.join("outside-link").is_symlink());
}

#[cfg(unix)]
#[test]
fn follow_links_cycle_fails_instead_of_emitting_incomplete_inventory() {
    use std::os::unix::fs::symlink;
    let temp = tempfile::tempdir().unwrap();
    let root = make_dir(temp.path(), "root");
    fs::write(root.join("real.txt"), "real").unwrap();
    symlink(&root, root.join("loop")).unwrap();
    let output = temp.path().join("inventory.json");
    cli()
        .arg("hashmap")
        .arg("--path")
        .arg(&root)
        .arg("--output")
        .arg(&output)
        .args(["--follow-symlinks", "--mem-mode", "stream"])
        .assert()
        .failure();
    assert!(!output.exists());
}

#[test]
fn report_without_a_format_returns_json() {
    let temp = tempfile::tempdir().unwrap();
    let map = temp.path().join("map.json");
    fs::write(
        &map,
        br#"{"entries":[{"path":"file.txt","hash":"ff","size":1}]}"#,
    )
    .unwrap();
    let out = cli()
        .arg("report")
        .arg("--from-map")
        .arg(&map)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let report: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(report["total_files"], 1);
}

#[test]
fn benchmark_respects_bytes_and_reports_real_algorithms_for_all() {
    cli()
        .args(["benchmark", "--algorithm", "all", "--size", "17"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("size: 17 bytes")
                .and(predicate::str::contains("blake3"))
                .and(predicate::str::contains("shake256")),
        );
    cli()
        .args(["benchmark", "--size", "999999999"])
        .assert()
        .failure();
}

#[cfg(target_os = "linux")]
fn lossy_root_fixture(parent: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    let selected = parent.join(OsStr::from_bytes(b"fixture-\xff"));
    let sibling = parent.join("fixture-\u{fffd}");
    assert_ne!(selected, sibling);
    assert_eq!(selected.to_string_lossy(), sibling.to_string_lossy());
    fs::create_dir(&selected).unwrap();
    fs::create_dir(&sibling).unwrap();
    (selected, sibling)
}

#[cfg(target_os = "linux")]
#[test]
fn cleanup_uses_native_root_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let (selected, sibling) = lossy_root_fixture(temp.path());
    let selected_empty = make_dir(&selected, "selected-empty");
    let sibling_empty = make_dir(&sibling, "sibling-empty");
    let sentinel = sibling.join("keep.txt");
    fs::write(&sentinel, b"unrelated").unwrap();
    let command = || {
        let mut cmd = cli();
        cmd.args(["removempty", "--path"]).arg(&selected);
        cmd
    };

    let preview = command().arg("--dry-run").assert().success();
    assert!(selected_empty.is_dir());
    assert!(sibling_empty.is_dir());
    assert_eq!(fs::read(&sentinel).unwrap(), b"unrelated");
    preview.stdout(
        predicate::str::contains("selected-empty")
            .and(predicate::str::contains("sibling-empty").not()),
    );

    command().assert().success();
    assert!(selected.is_dir());
    assert!(!selected_empty.exists());
    assert!(sibling_empty.is_dir());
    assert_eq!(fs::read(&sentinel).unwrap(), b"unrelated");
}

#[cfg(target_os = "linux")]
#[test]
fn rename_uses_native_root_bytes() {
    let temp = tempfile::tempdir().unwrap();
    let (selected, sibling) = lossy_root_fixture(temp.path());
    let source = selected.join("old.txt");
    let destination = selected.join("new.txt");
    let unrelated = sibling.join("old-other.txt");
    let unexpected = sibling.join("new-other.txt");
    fs::write(&source, b"selected").unwrap();
    fs::write(&unrelated, b"unrelated").unwrap();
    let command = || {
        let mut cmd = cli();
        cmd.args(["renamer", "--path"])
            .arg(&selected)
            .args(["--pattern", "old->new"]);
        cmd
    };

    let preview = command().arg("--dry-run").assert().success();
    assert_eq!(fs::read(&source).unwrap(), b"selected");
    assert!(!destination.exists());
    assert_eq!(fs::read(&unrelated).unwrap(), b"unrelated");
    assert!(!unexpected.exists());
    preview.stdout(
        predicate::str::contains("new.txt").and(predicate::str::contains("new-other.txt").not()),
    );

    command().assert().success();
    assert!(!source.exists());
    assert_eq!(fs::read(&destination).unwrap(), b"selected");
    assert_eq!(fs::read(&unrelated).unwrap(), b"unrelated");
    assert!(!unexpected.exists());
}

fn report_html(input: &Path) -> Command {
    let mut cmd = cli();
    cmd.args(["report", "--input"])
        .arg(input)
        .args(["--format", "html"]);
    cmd
}

#[test]
fn report_html_preserves_existing_destination_and_input() {
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("inventory.json");
    let output = input.with_extension("html");
    let inventory = br#"{"entries":[]}"#;
    let sentinel = b"existing HTML";
    fs::write(&input, inventory).unwrap();
    fs::write(&output, sentinel).unwrap();
    report_html(&input)
        .assert()
        .failure()
        .stderr(predicate::str::contains("refusing to overwrite"));
    assert_eq!(fs::read(&input).unwrap(), inventory);
    assert_eq!(fs::read(&output).unwrap(), sentinel);

    fs::write(&output, inventory).unwrap();
    report_html(&output)
        .assert()
        .failure()
        .stderr(predicate::str::contains("refusing to overwrite"));
    assert_eq!(fs::read(&output).unwrap(), inventory);
}

#[test]
fn report_html_validates_and_filters_inventory() {
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("inventory-雪.json");
    let output = input.with_extension("html");
    fs::write(&input, b"not JSON").unwrap();
    report_html(&input).assert().failure();
    assert!(!output.exists());

    fs::write(
        &input,
        br#"{"entries":[{"path":"<first>"},{"path":"excluded-entry"}],"private":"excluded-section"}"#,
    )
    .unwrap();
    report_html(&input)
        .args(["--include", "entries", "--top-n", "1"])
        .assert()
        .success();
    let html = fs::read_to_string(&output).unwrap();
    assert!(html.contains("&lt;first&gt;"));
    assert!(html.contains(r#""total_files": 2"#));
    assert!(!html.contains("<first>"));
    assert!(!html.contains("excluded-entry"));
    assert!(!html.contains("excluded-section"));
}

// macOS runners reject raw invalid UTF-8 filenames at fixture creation.
#[cfg(target_os = "linux")]
#[test]
fn report_html_uses_native_input_filename() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join(OsStr::from_bytes(b"inventory-\xff.json"));
    let lossy_sibling = temp.path().join("inventory-\u{fffd}.json");
    fs::write(&input, br#"{"unique":"native inventory"}"#).unwrap();
    fs::write(&lossy_sibling, br#"{"unique":"different inventory"}"#).unwrap();
    report_html(&input).assert().success();
    assert!(fs::read_to_string(input.with_extension("html"))
        .unwrap()
        .contains("native inventory"));
    assert!(!lossy_sibling.with_extension("html").exists());
}

#[cfg(unix)]
#[test]
fn report_html_refuses_dangling_symlink_destination() {
    use std::os::unix::fs::symlink;

    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("inventory.json");
    let output = input.with_extension("html");
    let target = temp.path().join("unexpected-target");
    let inventory = br#"{"entries":[]}"#;
    fs::write(&input, inventory).unwrap();
    symlink(&target, &output).unwrap();
    report_html(&input).assert().failure();
    assert_eq!(fs::read_link(&output).unwrap(), target);
    assert!(!target.exists());
    assert_eq!(fs::read(input).unwrap(), inventory);
}
