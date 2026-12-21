use anyhow::{Context, Result};
use log::{info, warn};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

/// Rename files under `path` according to a simple pattern.
/// Pattern format: "old->new" (replace occurrences of `old` in filenames with `new`).
/// If pattern does not contain "->", treat it as `old` and replace with empty string.
/// If `dry_run` is true, only print the planned renames.
/// Backward-compatible wrapper that calls the extended renamer with basic parameters.
pub fn rename_files(path: &Path, pattern: &str, dry_run: bool) -> Result<()> {
    // default git_diff_context = 3 for wrapper convenience
    rename_files_with_options(
        path,
        Some(pattern),
        None,
        None,
        false,
        dry_run,
        false,
        false,
        3,
        None,
    )
}

/// Advanced renamer that supports:
/// - `pattern` (+ optional `replace` if regex==true)
/// - `map` file (CSV or JSON) containing mapping pairs {src,dst} or two-column CSV
/// - `regex` flag: treat pattern as a regex and apply `replace` substitution on filenames
/// - `dry_run` and `git_diff` output options
#[allow(clippy::too_many_arguments)]
pub fn rename_files_with_options(
    path: &Path,
    pattern: Option<&str>,
    replace: Option<&str>,
    map: Option<&Path>,
    regex: bool,
    dry_run: bool,
    git_diff: bool,
    git_diff_body: bool,
    git_diff_context: usize,
    git_diff_output: Option<&Path>,
) -> Result<()> {
    let root = crate::io::checked_directory(path)?;
    let relative = |value: &str| crate::io::relative_file_path(Path::new(value));
    let mut plan: Vec<(PathBuf, PathBuf)> = Vec::new();

    if let Some(map_path) = map {
        match map_path
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("csv") => {
                let mut rdr = csv::ReaderBuilder::new()
                    .has_headers(false)
                    .from_path(map_path)?;
                for (i, result) in rdr.records().enumerate() {
                    let row = result?;
                    anyhow::ensure!(row.len() == 2, "expected two columns on row {}", i + 1);
                    let src = row.get(0).context("missing source")?;
                    let dst = row.get(1).context("missing destination")?;
                    if i == 0 && (src, dst) == ("src", "dst") {
                        continue;
                    }
                    plan.push((root.join(relative(src)?), root.join(relative(dst)?)));
                }
            }
            Some("json") => {
                #[derive(serde::Deserialize)]
                struct Mapping {
                    src: String,
                    dst: String,
                }
                let mappings: Vec<Mapping> = serde_json::from_reader(fs::File::open(map_path)?)?;
                for row in mappings {
                    plan.push((
                        root.join(relative(&row.src)?),
                        root.join(relative(&row.dst)?),
                    ));
                }
            }
            _ => anyhow::bail!("rename mapping must be a .csv or .json file"),
        }
    } else if let Some(pat) = pattern {
        let rule = if regex {
            Some(regex::Regex::new(pat)?)
        } else {
            None
        };
        let (from, to) = pat.split_once("->").unwrap_or((pat, ""));
        let substitute = if regex {
            replace.context("--replace is required with --regex")?
        } else {
            to
        };
        anyhow::ensure!(regex || !from.is_empty(), "rename pattern cannot be empty");
        for entry in WalkDir::new(&root).follow_links(false) {
            let entry = entry?;
            if !entry.file_type().is_file() {
                continue;
            }
            let p = entry.path();
            let fname = entry
                .file_name()
                .to_str()
                .context("rename pattern requires UTF-8 filenames")?;
            let new = match &rule {
                Some(rule) => rule.replace_all(fname, substitute).into_owned(),
                None => fname.replace(from, substitute),
            };
            if new != fname {
                let component = relative(&new)?;
                anyhow::ensure!(
                    component.components().count() == 1,
                    "replacement must be a filename: {new}"
                );
                plan.push((
                    p.to_path_buf(),
                    p.parent().context("file has no parent")?.join(component),
                ));
            }
        }
    } else {
        anyhow::bail!("provide --map or --pattern");
    }

    let mut sources = std::collections::HashSet::new();
    let mut destinations = std::collections::HashSet::new();
    let mut executable = Vec::new();
    for (src, dst) in plan {
        crate::io::reject_link_components(&src)?;
        crate::io::reject_link_components(&dst)?;
        anyhow::ensure!(
            fs::symlink_metadata(&src).is_ok_and(|m| m.is_file() && !crate::io::is_link(&m)),
            "rename source is not a regular file: {}",
            src.display()
        );
        anyhow::ensure!(
            sources.insert(src.clone()),
            "duplicate rename source: {}",
            src.display()
        );
        anyhow::ensure!(
            destinations.insert(dst.clone()),
            "duplicate rename destination: {}",
            dst.display()
        );
        match fs::symlink_metadata(&dst) {
            Ok(_) => eprintln!("Skipping existing target: {}", dst.display()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => executable.push((src, dst)),
            Err(e) => return Err(e).with_context(|| format!("inspect {}", dst.display())),
        }
    }
    let mut plan = executable;
    plan.sort_unstable_by(|a, b| a.0.cmp(&b.0));

    if plan.is_empty() {
        info!("No files to rename");
        return Ok(());
    }

    println!("Planned renames:");
    for (s, d) in &plan {
        if git_diff {
            let diff = crate::diff::format_rename_diff(s, d, git_diff_body, git_diff_context);
            if let Some(out_path) = git_diff_output {
                if let Err(e) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(out_path)
                    .and_then(|mut f| f.write_all(diff.as_bytes()))
                {
                    let _ = writeln!(
                        std::io::stderr(),
                        "warning: failed writing diff to {}: {}",
                        out_path.display(),
                        e
                    );
                }
            } else {
                println!("{}", diff);
            }
        } else {
            println!("{} -> {}", s.display(), d.display());
        }
    }

    if dry_run {
        println!("Dry-run mode; not performing renames");
        return Ok(());
    }

    // Stage under unique, private directories on each source filesystem, never deleting
    // a pre-existing "temporary" file. Publish without replacing a concurrent target.
    struct Staged {
        original: PathBuf,
        staged: PathBuf,
        destination: PathBuf,
        directory: tempfile::TempDir,
        published: bool,
    }

    let mut stages: Vec<Staged> = Vec::new();
    let run = (|| -> Result<()> {
        for (src, dst) in plan {
            crate::io::reject_link_components(&src)?;
            crate::io::reject_link_components(&dst)?;
            let dir = tempfile::Builder::new()
                .prefix(".folderoo-rename-")
                .tempdir_in(src.parent().context("source has no parent")?)?;
            let staged = dir.path().join("original");
            fs::rename(&src, &staged).with_context(|| format!("stage {}", src.display()))?;
            stages.push(Staged {
                original: src,
                staged,
                destination: dst,
                directory: dir,
                published: false,
            });
        }
        for item in &mut stages {
            crate::io::reject_link_components(&item.destination)?;
            fs::create_dir_all(item.destination.parent().context("target has no parent")?)?;
            crate::io::reject_link_components(&item.destination)?;
            fs::hard_link(&item.staged, &item.destination)
                .with_context(|| format!("publish {}", item.destination.display()))?;
            item.published = true;
        }
        Ok(())
    })();
    if let Err(error) = run {
        let mut recovery_paths = Vec::new();
        for entry in stages.into_iter().rev() {
            // Recover without overwriting an unrelated file that appeared after staging.
            if let Err(e) = crate::io::reject_link_components(&entry.original)
                .and_then(|_| fs::hard_link(&entry.staged, &entry.original).map_err(Into::into))
            {
                let retained = entry.directory.keep();
                recovery_paths.push(format!("{} ({})", retained.display(), e));
                continue;
            }
            if entry.published {
                warn!(
                    "Restored {}; inspect the already published copy at {}",
                    entry.original.display(),
                    entry.destination.display()
                );
            }
        }
        if !recovery_paths.is_empty() {
            return Err(error).context(format!(
                "rename failed; originals retained at {}",
                recovery_paths.join(", ")
            ));
        }
        return Err(error)
            .context("rename failed; originals restored; any published copies were kept");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{create_dir_all, write};
    use tempfile::tempdir;

    #[test]
    fn regex_rename_dry_run_no_change_files() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("root");
        create_dir_all(&root).unwrap();
        write(root.join("file1.txt"), b"hello").unwrap();
        write(root.join("file2.txt"), b"world").unwrap();

        // Generate distinct valid targets, while keeping apply in dry-run.
        let res = rename_files_with_options(
            &root,
            Some("file(\\d)"),
            Some("fileX$1"),
            None,
            true,
            true,
            true,
            true,
            3,
            None,
        );
        assert!(res.is_ok());

        // Dry-run should not have renamed files
        assert!(root.join("file1.txt").exists());
        assert!(root.join("file2.txt").exists());
    }

    #[test]
    fn map_file_rename_dry_run() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("root");
        create_dir_all(&root).unwrap();
        write(root.join("a.txt"), b"1").unwrap();

        // Prepare CSV mapping file
        let map_file = dir.path().join("map.csv");
        std::fs::write(&map_file, "a.txt,b.txt\n").unwrap();

        let res = rename_files_with_options(
            &root,
            None,
            None,
            Some(&map_file),
            false,
            true,
            true,
            true,
            3,
            None,
        );
        assert!(res.is_ok());
        // still unchanged after dry-run false? Wait dry_run true -> no change, we passed true so unchanged.
        assert!(root.join("a.txt").exists());
        assert!(!root.join("b.txt").exists());
    }

    #[test]
    fn transactional_rename_success() {
        // Test successful transactional rename (non-dry-run)
        let dir = tempdir().unwrap();
        let root = dir.path().join("root");
        create_dir_all(&root).unwrap();
        write(root.join("old_file1.txt"), b"content1").unwrap();
        write(root.join("old_file2.txt"), b"content2").unwrap();

        // Use pattern format "old->new" for non-regex string replacement
        let res = rename_files_with_options(
            &root,
            Some("old_->new_"),
            None,
            None,
            false, // simple string replacement
            false, // NOT dry-run
            false,
            false,
            3,
            None,
        );
        assert!(res.is_ok());

        // Files should be renamed
        assert!(
            !root.join("old_file1.txt").exists(),
            "old_file1.txt should be gone"
        );
        assert!(
            !root.join("old_file2.txt").exists(),
            "old_file2.txt should be gone"
        );
        assert!(
            root.join("new_file1.txt").exists(),
            "new_file1.txt should exist"
        );
        assert!(
            root.join("new_file2.txt").exists(),
            "new_file2.txt should exist"
        );

        // Content should be preserved
        assert_eq!(
            std::fs::read_to_string(root.join("new_file1.txt")).unwrap(),
            "content1"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("new_file2.txt")).unwrap(),
            "content2"
        );
    }

    #[test]
    fn transactional_rename_skips_existing() {
        // Test that renamer skips files where target already exists
        let dir = tempdir().unwrap();
        let root = dir.path().join("root");
        create_dir_all(&root).unwrap();
        write(root.join("file1.txt"), b"original").unwrap();
        write(root.join("fileX.txt"), b"existing").unwrap();

        let res = rename_files_with_options(
            &root,
            Some("file(\\d)"),
            Some("fileX"),
            None,
            true,
            false, // NOT dry-run
            false,
            false,
            3,
            None,
        );
        assert!(res.is_ok());

        // file1.txt should remain because fileX.txt already exists
        assert!(root.join("file1.txt").exists());
        assert!(root.join("fileX.txt").exists());

        // Existing file should be untouched
        assert_eq!(
            std::fs::read_to_string(root.join("fileX.txt")).unwrap(),
            "existing"
        );
    }

    #[test]
    fn transactional_rename_creates_subdirs() {
        // Test that renamer creates necessary subdirectories
        let dir = tempdir().unwrap();
        let root = dir.path().join("root");
        create_dir_all(&root).unwrap();
        write(root.join("file.txt"), b"content").unwrap();

        // Map to a subdirectory that doesn't exist - use explicit 2-column CSV
        let map_file = dir.path().join("map.csv");
        std::fs::write(&map_file, "src,dst\nfile.txt,subdir/renamed.txt\n").unwrap();

        let res = rename_files_with_options(
            &root,
            None,
            None,
            Some(&map_file),
            false,
            false, // NOT dry-run
            false,
            false,
            3,
            None,
        );
        assert!(res.is_ok(), "rename operation should succeed");

        // Original file should be gone
        assert!(
            !root.join("file.txt").exists(),
            "Original file should be moved"
        );
        // Subdirectory should exist
        assert!(
            root.join("subdir").exists(),
            "Subdirectory should be created"
        );
        // File should be in new location
        assert!(
            root.join("subdir").join("renamed.txt").exists(),
            "File should be in subdirectory"
        );
        // Content should be preserved
        assert_eq!(
            std::fs::read_to_string(root.join("subdir").join("renamed.txt")).unwrap(),
            "content"
        );
    }

    #[test]
    fn transactional_rename_with_json_map() {
        // Test JSON mapping file support
        let dir = tempdir().unwrap();
        let root = dir.path().join("root");
        create_dir_all(&root).unwrap();
        write(root.join("a.txt"), b"a").unwrap();
        write(root.join("b.txt"), b"b").unwrap();

        let map_file = dir.path().join("map.json");
        let json_content = r#"[
            {"src": "a.txt", "dst": "alpha.txt"},
            {"src": "b.txt", "dst": "beta.txt"}
        ]"#;
        std::fs::write(&map_file, json_content).unwrap();

        let res = rename_files_with_options(
            &root,
            None,
            None,
            Some(&map_file),
            false,
            false, // NOT dry-run
            false,
            false,
            3,
            None,
        );
        assert!(res.is_ok());

        assert!(!root.join("a.txt").exists());
        assert!(!root.join("b.txt").exists());
        assert!(root.join("alpha.txt").exists());
        assert!(root.join("beta.txt").exists());
    }

    #[test]
    fn regex_pattern_replacement() {
        // Test regex pattern matching and replacement
        let dir = tempdir().unwrap();
        let root = dir.path().join("root");
        create_dir_all(&root).unwrap();
        write(root.join("photo_001.jpg"), b"1").unwrap();
        write(root.join("photo_002.jpg"), b"2").unwrap();

        let res = rename_files_with_options(
            &root,
            Some("photo_(\\d+)"),
            Some("image_$1"),
            None,
            true,  // regex mode
            false, // NOT dry-run
            false,
            false,
            3,
            None,
        );
        assert!(res.is_ok());

        assert!(!root.join("photo_001.jpg").exists());
        assert!(!root.join("photo_002.jpg").exists());
        assert!(root.join("image_001.jpg").exists());
        assert!(root.join("image_002.jpg").exists());
    }
}
