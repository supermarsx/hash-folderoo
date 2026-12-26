use std::fs;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};

/// Render a simple HTML view for a benchmark JSON report produced by
/// `run_benchmark_and_save`. The JSON is embedded in a <pre> block with
/// minimal HTML-escaping so the file can be opened in a browser.
pub fn render_json_to_html(input_json: &Path, out_html: &Path) -> Result<()> {
    let json = fs::read_to_string(input_json)?;
    write_html(&json, out_html, "Benchmark Report")
}

fn write_html(json: &str, out_html: &Path, title: &str) -> Result<()> {
    // Minimal HTML-escape for safety
    let escaped = json
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");

    let html = format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>{title}</title>\n<style>body {{ font-family: system-ui, -apple-system, Roboto, 'Segoe UI', Helvetica, Arial; padding: 1rem; }} pre {{ background:#f6f8fa; padding:1rem; border-radius:6px; overflow:auto; }}</style>\n</head>\n<body>\n<h1>{title}</h1>\n<pre>{}</pre>\n</body>\n</html>",
        escaped
    );

    let parent = out_html
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(html.as_bytes())?;
    temp.persist_noclobber(out_html).map_err(|error| {
        if error.error.kind() == std::io::ErrorKind::AlreadyExists {
            anyhow::anyhow!(
                "refusing to overwrite existing HTML destination: {}",
                out_html.display()
            )
        } else {
            anyhow::Error::new(error.error).context(format!(
                "could not save HTML report: {}",
                out_html.display()
            ))
        }
    })?;
    Ok(())
}

/// Generate a report from a saved JSON report file. This matches the
/// library-level export expected by the CLI: `generate_report(input, format, include, top_n)`.
/// For `format == "html"` a sidecar HTML file is written next to the input JSON.
/// For `format == "json"` we print an enriched JSON that includes a `total_files` key.
/// For `format == "yaml"` we print the enriched data as YAML.
/// For `format == "csv"` we print entries as CSV rows (path, hash, size, mtime).
pub fn generate_report(input: &str, format: &str, include: &[String], top_n: usize) -> Result<()> {
    generate_report_from_path(Path::new(input), format, include, top_n)
}

/// Generate a report without converting the input filename to UTF-8.
pub fn generate_report_from_path(
    in_path: &Path,
    format: &str,
    include: &[String],
    top_n: usize,
) -> Result<()> {
    match format.to_lowercase().as_str() {
        "html" => {
            let out = in_path.with_extension("html");
            let report = enrich_report(in_path, include, top_n)?;
            write_html(
                &serde_json::to_string_pretty(&report)?,
                &out,
                "Inventory Report",
            )?;
            println!("Wrote report HTML to {}", out.display());
            Ok(())
        }
        "json" => {
            let v = enrich_report(in_path, include, top_n)?;
            let pretty = serde_json::to_string_pretty(&v)?;
            println!("{}", pretty);
            Ok(())
        }
        "yaml" | "yml" => {
            let v = enrich_report(in_path, include, top_n)?;
            let yaml = serde_yaml::to_string(&v)?;
            println!("{}", yaml);
            Ok(())
        }
        "csv" => {
            let v = enrich_report(in_path, include, top_n)?;
            write_csv_report(&v)?;
            Ok(())
        }
        other => {
            anyhow::bail!(
                "unsupported report format '{}'; supported: json, yaml, csv, html",
                other
            );
        }
    }
}

/// Keys that are always preserved in report output regardless of the include filter.
const ALWAYS_KEEP_KEYS: &[&str] = &["version", "total_files", "algorithm"];

/// Read the input JSON, enrich with `total_files`, and apply `include`/`top_n` filtering.
fn enrich_report(in_path: &Path, include: &[String], top_n: usize) -> Result<serde_json::Value> {
    let s = fs::read_to_string(in_path)
        .with_context(|| format!("could not read input report: {}", in_path.display()))?;
    let mut v: serde_json::Value = serde_json::from_str(&s)
        .with_context(|| format!("invalid JSON report: {}", in_path.display()))?;
    let total = v
        .get("entries")
        .and_then(|e| e.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    if let Some(obj) = v.as_object_mut() {
        obj.insert(
            "total_files".to_string(),
            serde_json::Value::Number(serde_json::Number::from(total)),
        );
    }

    // Apply include filter: keep only the specified top-level keys plus ALWAYS_KEEP_KEYS.
    if !include.is_empty() {
        if let Some(obj) = v.as_object_mut() {
            let keys_to_keep: Vec<String> = obj
                .keys()
                .filter(|k| {
                    ALWAYS_KEEP_KEYS.contains(&k.as_str()) || include.iter().any(|i| i == *k)
                })
                .cloned()
                .collect();
            let all_keys: Vec<String> = obj.keys().cloned().collect();
            for key in all_keys {
                if !keys_to_keep.contains(&key) {
                    obj.remove(&key);
                }
            }
        }
    }

    // Apply top_n: if the value has an "entries" array, truncate to at most top_n items.
    if top_n > 0 {
        if let Some(entries) = v.get_mut("entries").and_then(|e| e.as_array_mut()) {
            entries.truncate(top_n);
        }
    }

    Ok(v)
}

/// Write CSV output for the entries in the report.
/// Headers are sorted alphabetically for deterministic output.
fn write_csv_report(v: &serde_json::Value) -> Result<()> {
    let mut wtr = csv::Writer::from_writer(std::io::stdout());

    if let Some(entries) = v.get("entries").and_then(|e| e.as_array()) {
        // Determine columns from first entry, sorted for deterministic order
        if let Some(first) = entries.first().and_then(|e| e.as_object()) {
            let mut headers: Vec<&String> = first.keys().collect();
            headers.sort();
            wtr.write_record(&headers)?;
            for entry in entries {
                if let Some(obj) = entry.as_object() {
                    let row: Vec<String> = headers
                        .iter()
                        .map(|h| match obj.get(*h) {
                            Some(serde_json::Value::String(s)) => s.clone(),
                            Some(v) => v.to_string(),
                            None => String::new(),
                        })
                        .collect();
                    wtr.write_record(&row)?;
                }
            }
        }
    } else {
        // No entries array; output the top-level keys as a single row (sorted)
        if let Some(obj) = v.as_object() {
            let mut headers: Vec<&String> = obj.keys().collect();
            headers.sort();
            wtr.write_record(&headers)?;
            let row: Vec<String> = headers
                .iter()
                .map(|h| match obj.get(*h) {
                    Some(serde_json::Value::String(s)) => s.clone(),
                    Some(v) => v.to_string(),
                    None => String::new(),
                })
                .collect();
            wtr.write_record(&row)?;
        }
    }
    wtr.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn render_bench_json_to_html_roundtrip() {
        let tmp = env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let in_path = tmp.join(format!("bench-{}.json", ts));
        let out_path = tmp.join(format!("bench-{}.html", ts));

        let sample = r#"{"algorithm":"testalg","size_mb":1,"time_s":0.123456,"throughput_mb_s":8.10,"timestamp_unix":1234567890}"#;
        fs::write(&in_path, sample).expect("write sample json");

        render_json_to_html(&in_path, &out_path).expect("render html");

        let html = fs::read_to_string(&out_path).expect("read html");
        assert!(html.contains("<pre>"));
        assert!(html.contains("testalg"));

        // cleanup (best effort)
        let _ = fs::remove_file(in_path);
        let _ = fs::remove_file(out_path);
    }

    #[test]
    fn html_escapes_dangerous_chars() {
        let tmp = env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let in_path = tmp.join(format!("escape-{}.json", ts));
        let out_path = tmp.join(format!("escape-{}.html", ts));

        let sample = r#"{"algorithm":"<script>alert('xss')</script>","size_mb":1}"#;
        fs::write(&in_path, sample).expect("write sample json");

        render_json_to_html(&in_path, &out_path).expect("render html");

        let html = fs::read_to_string(&out_path).expect("read html");
        assert!(html.contains("&lt;script&gt;"));
        assert!(html.contains("&lt;/script&gt;"));
        assert!(!html.contains("<script>"));

        let _ = fs::remove_file(in_path);
        let _ = fs::remove_file(out_path);
    }

    #[test]
    fn generate_report_json_enriches_with_total() {
        let tmp = env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let in_path = tmp.join(format!("report-{}.json", ts));

        let sample = r#"{"version":"1","entries":[{"path":"a.txt"},{"path":"b.txt"}]}"#;
        fs::write(&in_path, sample).expect("write sample json");

        // This would print to stdout; we can't easily capture it in a unit test
        // but we can at least verify it doesn't panic
        let result = generate_report(in_path.to_str().unwrap(), "json", &[], 10);
        assert!(result.is_ok());

        let _ = fs::remove_file(in_path);
    }

    #[test]
    fn generate_report_html_creates_file() {
        let tmp = env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let in_path = tmp.join(format!("gen-{}.json", ts));
        let out_path = tmp.join(format!("gen-{}.html", ts));

        let sample = r#"{"algorithm":"blake3","size_mb":64}"#;
        fs::write(&in_path, sample).expect("write sample json");

        let result = generate_report(in_path.to_str().unwrap(), "html", &[], 10);
        assert!(result.is_ok());
        assert!(out_path.exists());

        let html = fs::read_to_string(&out_path).expect("read html");
        assert!(html.contains("blake3"));
        assert!(html.contains("<!doctype html>"));

        let _ = fs::remove_file(in_path);
        let _ = fs::remove_file(out_path);
    }

    #[test]
    fn generate_report_nonexistent_file() {
        let result = generate_report("/nonexistent/path/to/file.json", "html", &[], 10);
        assert!(result.is_err());
    }

    #[test]
    fn render_empty_json() {
        let tmp = env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let in_path = tmp.join(format!("empty-{}.json", ts));
        let out_path = tmp.join(format!("empty-{}.html", ts));

        fs::write(&in_path, "{}").expect("write empty json");

        let result = render_json_to_html(&in_path, &out_path);
        assert!(result.is_ok());

        let html = fs::read_to_string(&out_path).expect("read html");
        assert!(html.contains("{}"));

        let _ = fs::remove_file(in_path);
        let _ = fs::remove_file(out_path);
    }

    #[test]
    fn html_output_has_proper_structure() {
        let tmp = env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let in_path = tmp.join(format!("struct-{}.json", ts));
        let out_path = tmp.join(format!("struct-{}.html", ts));

        let sample = r#"{"test":"data"}"#;
        fs::write(&in_path, sample).expect("write sample json");

        render_json_to_html(&in_path, &out_path).expect("render html");

        let html = fs::read_to_string(&out_path).expect("read html");
        assert!(html.contains("<!doctype html>"));
        assert!(html.contains("<html lang=\"en\">"));
        assert!(html.contains("<head>"));
        assert!(html.contains("<meta charset=\"utf-8\">"));
        assert!(html.contains("<title>Benchmark Report</title>"));
        assert!(html.contains("<style>"));
        assert!(html.contains("<body>"));
        assert!(html.contains("<h1>Benchmark Report</h1>"));
        assert!(html.contains("<pre>"));
        assert!(html.contains("</pre>"));
        assert!(html.contains("</body>"));
        assert!(html.contains("</html>"));

        let _ = fs::remove_file(in_path);
        let _ = fs::remove_file(out_path);
    }

    #[test]
    fn generate_report_yaml_output() {
        let tmp = env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let in_path = tmp.join(format!("yaml-report-{}.json", ts));

        let sample = r#"{"version":"1","entries":[{"path":"a.txt","hash":"abc"},{"path":"b.txt","hash":"def"}]}"#;
        fs::write(&in_path, sample).expect("write sample json");

        let result = generate_report(in_path.to_str().unwrap(), "yaml", &[], 0);
        assert!(result.is_ok());

        let _ = fs::remove_file(in_path);
    }

    #[test]
    fn generate_report_csv_output() {
        let tmp = env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let in_path = tmp.join(format!("csv-report-{}.json", ts));

        let sample = r#"{"version":"1","entries":[{"path":"a.txt","hash":"abc"},{"path":"b.txt","hash":"def"}]}"#;
        fs::write(&in_path, sample).expect("write sample json");

        let result = generate_report(in_path.to_str().unwrap(), "csv", &[], 0);
        assert!(result.is_ok());

        let _ = fs::remove_file(in_path);
    }

    #[test]
    fn generate_report_unsupported_format_errors() {
        let tmp = env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let in_path = tmp.join(format!("unsupported-{}.json", ts));

        fs::write(&in_path, r#"{"version":"1"}"#).expect("write sample json");

        let result = generate_report(in_path.to_str().unwrap(), "xml", &[], 0);
        assert!(result.is_err());

        let _ = fs::remove_file(in_path);
    }

    #[test]
    fn enrich_report_include_filter() {
        let tmp = env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let in_path = tmp.join(format!("filter-{}.json", ts));

        let sample =
            r#"{"version":"1","entries":[{"path":"a.txt"}],"stats":{"count":1},"extra":"data"}"#;
        fs::write(&in_path, sample).expect("write sample json");

        let result = enrich_report(&in_path, &["entries".to_string()], 0).unwrap();

        // Should keep version (always), total_files (always), and entries (included)
        let obj = result.as_object().unwrap();
        assert!(obj.contains_key("version"));
        assert!(obj.contains_key("total_files"));
        assert!(obj.contains_key("entries"));
        // Should not keep stats or extra
        assert!(!obj.contains_key("stats"));
        assert!(!obj.contains_key("extra"));

        let _ = fs::remove_file(in_path);
    }

    #[test]
    fn enrich_report_top_n_truncates() {
        let tmp = env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let in_path = tmp.join(format!("topn-{}.json", ts));

        let sample =
            r#"{"version":"1","entries":[{"path":"a.txt"},{"path":"b.txt"},{"path":"c.txt"}]}"#;
        fs::write(&in_path, sample).expect("write sample json");

        let result = enrich_report(&in_path, &[], 2).unwrap();

        let entries = result.get("entries").unwrap().as_array().unwrap();
        assert_eq!(entries.len(), 2, "top_n=2 should truncate to 2 entries");

        let _ = fs::remove_file(in_path);
    }

    #[test]
    fn enrich_report_no_filter_keeps_all() {
        let tmp = env::temp_dir();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let in_path = tmp.join(format!("nofilter-{}.json", ts));

        let sample = r#"{"version":"1","entries":[{"path":"a.txt"}],"stats":{"count":1}}"#;
        fs::write(&in_path, sample).expect("write sample json");

        let result = enrich_report(&in_path, &[], 0).unwrap();

        let obj = result.as_object().unwrap();
        assert!(obj.contains_key("version"));
        assert!(obj.contains_key("entries"));
        assert!(obj.contains_key("stats"));
        assert!(obj.contains_key("total_files"));

        let _ = fs::remove_file(in_path);
    }
}
