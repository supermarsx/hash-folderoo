use anyhow::Result;
use globset::{Glob, GlobSet};
use std::fs;
use std::io::Write;
use std::path::Path;

/// Remove empty directories in `path` using post-order traversal.
/// `min_depth` controls the minimum depth at which directories may be removed.
/// `excludes` is a list of glob patterns (relative to `path`) to skip removal.
#[allow(clippy::too_many_arguments)]
pub fn remove_empty_directories(
    path: &Path,
    dry_run: bool,
    min_depth: Option<usize>,
    excludes: &[String],
    git_diff: bool,
    git_diff_body: bool,
    git_diff_context: usize,
    git_diff_output: Option<&Path>,
) -> Result<()> {
    let root = crate::io::checked_directory(path)?;

    let globset = if excludes.is_empty() {
        None
    } else {
        let mut builder = globset::GlobSetBuilder::new();
        for pat in excludes {
            builder.add(Glob::new(pat)?);
        }
        Some(builder.build()?)
    };

    // The scan root is an anchor, never itself a cleanup target.
    let min_allowed = min_depth.unwrap_or(1).max(1);

    #[allow(clippy::too_many_arguments, clippy::only_used_in_recursion)]
    fn helper(
        p: &Path,
        dry_run: bool,
        git_diff: bool,
        _git_diff_body: bool,
        _git_diff_context: usize,
        git_diff_output: Option<&Path>,
        root: &Path,
        depth: usize,
        min_allowed: usize,
        excludes: &Option<GlobSet>,
    ) -> Result<bool> {
        let rel = p.strip_prefix(root)?;
        if depth > 0 && excludes.as_ref().is_some_and(|gs| gs.is_match(rel)) {
            return Ok(false);
        }

        let mut is_empty = true;
        for entry in fs::read_dir(p)? {
            let e = entry?;
            let pth = e.path();
            let metadata = fs::symlink_metadata(&pth)?;
            if metadata.is_dir() && !crate::io::is_link(&metadata) {
                let child_empty = helper(
                    &pth,
                    dry_run,
                    git_diff,
                    _git_diff_body,
                    _git_diff_context,
                    git_diff_output,
                    root,
                    depth + 1,
                    min_allowed,
                    excludes,
                )?;
                if !child_empty {
                    is_empty = false;
                }
            } else {
                is_empty = false;
            }
        }

        if is_empty && depth >= min_allowed {
            if dry_run {
                if git_diff {
                    let diff = crate::diff::format_remove_dir_diff(p);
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
                    println!("Would remove empty directory: {}", p.display());
                }
            } else {
                if git_diff {
                    let diff = crate::diff::format_remove_dir_diff(p);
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
                    println!("Removing empty directory: {}", p.display());
                }
                crate::io::reject_link_components(p)?;
                fs::remove_dir(p)?;
            }
            return Ok(true);
        }

        // An empty directory that remains due to depth still occupies its parent.
        Ok(false)
    }

    // start recursion
    helper(
        &root,
        dry_run,
        git_diff,
        git_diff_body,
        git_diff_context,
        git_diff_output,
        &root,
        0,
        min_allowed,
        &globset,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{create_dir_all, File};
    use tempfile::tempdir;

    #[test]
    fn respects_min_depth_and_excludes() {
        let dir = tempdir().unwrap();
        let root = dir.path().join("root");
        create_dir_all(root.join("a").join("b")).unwrap();
        create_dir_all(root.join("keep")).unwrap();
        create_dir_all(root.join("top_empty")).unwrap();
        File::create(root.join("keep").join("file.txt")).unwrap();
        remove_empty_directories(
            &root,
            false,
            Some(2),
            &["keep/**".to_string()],
            false,
            false,
            3,
            None,
        )
        .unwrap();
        assert!(root.join("a").exists());
        assert!(!root.join("a").join("b").exists());
        assert!(root.join("keep").exists());
        assert!(root.join("top_empty").exists());
    }
}
