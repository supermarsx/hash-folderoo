use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::algorithms::Algorithm;
use crate::hash::hash_path_with_pool;
use crate::io;
use crate::memory::MemoryMode;
use crate::pipeline::Pipeline;

/// Comparison report describing differences between two maps.
#[derive(Debug, Serialize, Deserialize)]
pub struct ComparisonReport {
    pub identical: Vec<io::MapEntry>,
    /// (source, target)
    pub changed: Vec<(io::MapEntry, io::MapEntry)>,
    /// (source, target) -- same hash, different path
    pub moved: Vec<(io::MapEntry, io::MapEntry)>,
    pub missing: Vec<io::MapEntry>, // in source but not in target
    pub new: Vec<io::MapEntry>,     // in target but not in source
}

impl ComparisonReport {
    pub fn new() -> Self {
        Self {
            identical: Vec::new(),
            changed: Vec::new(),
            moved: Vec::new(),
            missing: Vec::new(),
            new: Vec::new(),
        }
    }
}

impl Default for ComparisonReport {
    fn default() -> Self {
        Self::new()
    }
}

/// Load a map from either a file (json/csv) or by hashing a directory.
/// `input` may be a path to a file (json/csv) or a directory.
/// When hashing a directory the provided `algorithm` is used with balanced memory mode.
pub fn get_map_from_input(input: &str, algorithm: Algorithm) -> Result<Vec<io::MapEntry>> {
    let p = Path::new(input);

    if p.exists() && p.is_file() {
        // Try file extension first
        if let Some(ext) = p.extension().and_then(|s| s.to_str()) {
            match ext.to_lowercase().as_str() {
                "json" => {
                    return io::load_map_from_json(p)
                        .with_context(|| format!("loading json {:?}", p))
                }
                "csv" => {
                    return io::load_map_from_csv(p).with_context(|| format!("loading csv {:?}", p))
                }
                _ => {}
            }
        }

        // Fallback: try json then csv
        if let Ok(m) = io::load_map_from_json(p) {
            return Ok(m);
        }
        if let Ok(m) = io::load_map_from_csv(p) {
            return Ok(m);
        }

        anyhow::bail!("unsupported or invalid map file: {:?}", p);
    }

    if p.exists() && p.is_dir() {
        // Hash the directory using pipeline similar to hashmap command.
        let alg = algorithm;
        let probe = alg.create();
        let out_len = probe.info().output_len_default;

        let pipeline = Pipeline::new(MemoryMode::Balanced);

        let entries: Arc<Mutex<Vec<io::MapEntry>>> = Arc::new(Mutex::new(Vec::new()));
        let entries_clone = entries.clone();

        let alg_for_worker = alg;
        let worker = move |path_buf: PathBuf,
                           buffer_pool: Arc<crate::memory::BufferPool>|
              -> anyhow::Result<()> {
            let rel = path_buf
                .to_str()
                .context("map path must be UTF-8")?
                .to_owned();
            let metadata = path_buf.metadata()?;
            anyhow::ensure!(
                metadata.is_file(),
                "file changed while scanning: {}",
                path_buf.display()
            );
            let size = metadata.len();
            let mtime = metadata
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|dur| dur.as_secs() as i64);
            let mut hasher = alg_for_worker.create();
            hash_path_with_pool(hasher.as_mut(), &path_buf, &buffer_pool)?;
            let h = hasher.finalize_hex(out_len);
            let me = io::MapEntry {
                path: rel,
                hash: h,
                size,
                mtime,
            };
            let mut guard = entries_clone.lock().unwrap();
            guard.push(me);
            Ok(())
        };

        pipeline
            .run(p, &[], None, false, true, worker)
            .context("running pipeline to build map")?;

        let mut vec = entries.lock().unwrap().clone();
        vec.sort_by(|a, b| a.path.cmp(&b.path));
        return Ok(vec);
    }

    anyhow::bail!("input path does not exist: {}", input);
}

/// Load inputs into a common relative namespace and retain format provenance.
pub fn compare_inputs(
    source: &Path,
    target: &Path,
    algorithm: Algorithm,
) -> Result<(ComparisonReport, Option<PathBuf>, Option<PathBuf>)> {
    let source = comparable_input(source, algorithm)?;
    let target = comparable_input(target, algorithm)?;
    if let (Some(a), Some(b)) = (&source.algorithm, &target.algorithm) {
        anyhow::ensure!(
            a == b,
            "map algorithms or output lengths differ: {:?} vs {:?}",
            a,
            b
        );
    }
    Ok((
        compare_maps(source.entries, target.entries),
        source.root,
        target.root,
    ))
}

struct ComparableInput {
    entries: Vec<io::MapEntry>,
    root: Option<PathBuf>,
    algorithm: Option<(String, usize)>,
}

fn comparable_input(path: &Path, algorithm: Algorithm) -> Result<ComparableInput> {
    let (path, root, provenance) = if path.is_dir() {
        let path = io::checked_directory(path)?;
        let info = algorithm.create().info();
        (
            path.clone(),
            Some(path),
            Some((info.name, info.output_len_default)),
        )
    } else {
        let path = io::absolute_path(path)?;
        let mut root = None;
        let mut provenance = None;
        if path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("json"))
        {
            let value: serde_json::Value = serde_json::from_reader(std::fs::File::open(&path)?)?;
            if let Some(raw) = value.get("root") {
                let p = PathBuf::from(raw.as_str().context("map root must be a path string")?);
                anyhow::ensure!(
                    p.is_absolute(),
                    "map root must be absolute: {}",
                    p.display()
                );
                root = Some(io::absolute_path(&p)?);
            }
            if let Some(meta) = value.get("algorithm") {
                let name = meta
                    .get("name")
                    .and_then(|v| v.as_str())
                    .context("invalid map algorithm metadata")?;
                let implementation = Algorithm::from_name(name).context("unknown map algorithm")?;
                let info = implementation.create().info();
                let len = match meta.pointer("/params/xof_length") {
                    Some(v) => usize::try_from(v.as_u64().context("invalid map digest length")?)?,
                    None => info.output_len_default,
                };
                anyhow::ensure!(len > 0, "map digest lengths cannot be zero");
                provenance = Some((info.name, len));
            }
        }
        (path, root, provenance)
    };
    let mut entries =
        get_map_from_input(path.to_str().context("map path must be UTF-8")?, algorithm)?;
    let mut seen = std::collections::HashSet::new();
    for entry in &mut entries {
        let input = Path::new(&entry.path);
        let relative = match root.as_deref() {
            Some(root) if input.is_absolute() => input
                .strip_prefix(root)
                .with_context(|| format!("entry lies outside the map root: {}", input.display()))?,
            _ => input,
        };
        // Unrooted legacy maps can still be compared, but never drive copy execution.
        let normalized = if root.is_none() && input.is_absolute() {
            io::absolute_path(input)?
        } else {
            io::relative_file_path(relative)?
        };
        let key = normalized.to_str().context("map entry must be UTF-8")?;
        entry.path = if cfg!(windows) {
            key.replace('\\', "/")
        } else {
            key.to_owned()
        };
        anyhow::ensure!(
            seen.insert(entry.path.clone()),
            "duplicate map entry: {}",
            entry.path
        );
    }
    Ok(ComparableInput {
        entries,
        root,
        algorithm: provenance,
    })
}

/// Compare two maps (source and target) and produce a ComparisonReport.
///
/// Rules:
/// - Identical: same path present in both with same hash
/// - Changed: same path present in both with different hash
/// - Moved: same hash present in both but different paths (pair source->target)
/// - Missing: entry present in source but its hash not present in target and path not present
/// - New: entry present in target but its hash not present in source and path not present
pub fn compare_maps(source: Vec<io::MapEntry>, target: Vec<io::MapEntry>) -> ComparisonReport {
    use std::collections::{BTreeMap, HashMap, VecDeque};

    let mut report = ComparisonReport::new();
    let source: BTreeMap<_, _> = source.into_iter().map(|e| (e.path.clone(), e)).collect();
    let mut target: BTreeMap<_, _> = target.into_iter().map(|e| (e.path.clone(), e)).collect();
    let mut unmatched_source = Vec::new();

    // Claim all same-path matches first, even if a duplicate hash could be a move.
    for (path, entry) in source {
        if let Some(other) = target.remove(&path) {
            if entry.hash == other.hash && entry.size == other.size {
                report.identical.push(entry);
            } else {
                report.changed.push((entry, other));
            }
        } else {
            unmatched_source.push(entry);
        }
    }

    let mut by_content: HashMap<(String, u64), VecDeque<io::MapEntry>> = HashMap::new();
    for (_, entry) in target {
        by_content
            .entry((entry.hash.clone(), entry.size))
            .or_default()
            .push_back(entry);
    }
    for entry in unmatched_source {
        let key = (entry.hash.clone(), entry.size);
        match by_content.get_mut(&key).and_then(VecDeque::pop_front) {
            Some(other) => report.moved.push((entry, other)),
            None => report.missing.push(entry),
        }
    }
    report.new.extend(by_content.into_values().flatten());
    report.new.sort_unstable_by(|a, b| a.path.cmp(&b.path));

    report
}

/// Save or print a comparison report.
/// If `output` is Some(path) the report is written to that file, otherwise printed to stdout.
/// `format` is "json" or "csv".
pub fn write_report(report: &ComparisonReport, output: Option<&Path>, format: &str) -> Result<()> {
    let fmt = format.to_lowercase();
    match fmt.as_str() {
        "json" => {
            if let Some(p) = output {
                // write full report as json
                io::write_json(p, report).with_context(|| format!("write json {:?}", p))?;
            } else {
                let data = serde_json::to_vec_pretty(report).context("serialize report to json")?;
                std::io::stdout().write_all(&data)?;
            }
            Ok(())
        }
        "csv" => {
            // Emit a flat CSV with rows describing each observed change.
            #[derive(Serialize)]
            struct Row<'a> {
                status: &'a str,
                source_path: Option<&'a str>,
                source_hash: Option<&'a str>,
                source_size: Option<u64>,
                target_path: Option<&'a str>,
                target_hash: Option<&'a str>,
                target_size: Option<u64>,
            }

            let mut rows: Vec<Row> = Vec::new();
            for r in &report.identical {
                rows.push(Row {
                    status: "identical",
                    source_path: Some(&r.path),
                    source_hash: Some(&r.hash),
                    source_size: Some(r.size),
                    target_path: Some(&r.path),
                    target_hash: Some(&r.hash),
                    target_size: Some(r.size),
                });
            }
            for (s, t) in &report.changed {
                rows.push(Row {
                    status: "changed",
                    source_path: Some(&s.path),
                    source_hash: Some(&s.hash),
                    source_size: Some(s.size),
                    target_path: Some(&t.path),
                    target_hash: Some(&t.hash),
                    target_size: Some(t.size),
                });
            }
            for (s, t) in &report.moved {
                rows.push(Row {
                    status: "moved",
                    source_path: Some(&s.path),
                    source_hash: Some(&s.hash),
                    source_size: Some(s.size),
                    target_path: Some(&t.path),
                    target_hash: Some(&t.hash),
                    target_size: Some(t.size),
                });
            }
            for s in &report.missing {
                rows.push(Row {
                    status: "missing",
                    source_path: Some(&s.path),
                    source_hash: Some(&s.hash),
                    source_size: Some(s.size),
                    target_path: None,
                    target_hash: None,
                    target_size: None,
                });
            }
            for t in &report.new {
                rows.push(Row {
                    status: "new",
                    source_path: None,
                    source_hash: None,
                    source_size: None,
                    target_path: Some(&t.path),
                    target_hash: Some(&t.hash),
                    target_size: Some(t.size),
                });
            }

            if let Some(p) = output {
                io::write_csv(p, &rows).with_context(|| format!("write csv {:?}", p))?;
            } else {
                let mut wtr = csv::Writer::from_writer(std::io::stdout());
                for row in rows {
                    wtr.serialize(row)?;
                }
                wtr.flush()?;
            }
            Ok(())
        }
        other => anyhow::bail!("unsupported format: {}", other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compare_basic() {
        let a = vec![
            io::MapEntry {
                path: "a.txt".into(),
                hash: "h1".into(),
                size: 1,
                mtime: None,
            },
            io::MapEntry {
                path: "b.txt".into(),
                hash: "h2".into(),
                size: 2,
                mtime: None,
            },
            io::MapEntry {
                path: "c.txt".into(),
                hash: "h3".into(),
                size: 3,
                mtime: None,
            },
        ];
        let b = vec![
            io::MapEntry {
                path: "a.txt".into(),
                hash: "h1".into(),
                size: 1,
                mtime: None,
            }, // identical
            io::MapEntry {
                path: "b.txt".into(),
                hash: "h2b".into(),
                size: 2,
                mtime: None,
            }, // changed
            io::MapEntry {
                path: "d.txt".into(),
                hash: "h3".into(),
                size: 3,
                mtime: None,
            }, // moved (c -> d)
            io::MapEntry {
                path: "e.txt".into(),
                hash: "h4".into(),
                size: 4,
                mtime: None,
            }, // new
        ];

        let r = compare_maps(a, b);
        assert_eq!(r.identical.len(), 1);
        assert_eq!(r.changed.len(), 1);
        assert_eq!(r.moved.len(), 1);
        assert_eq!(r.missing.len(), 0);
        assert_eq!(r.new.len(), 1);
    }
}
