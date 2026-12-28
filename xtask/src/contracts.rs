//! DOCC contracts (v2 architecture, `docs/architecture-v2.md`): every workspace crate declares
//! its residency class in `[package.metadata.docc]` and carries a contract header at the top of
//! its entry file (`src/lib.rs`, else `src/main.rs`).
//!
//! The header is the v2 §1.4 Doc-Header: purpose and non-goals, invariants, complexity and
//! budget, ownership and residency, thread-safety and degradation. A crate that skips either the
//! class or a label fails the check; `cargo xtask contracts` is the gate.

use std::path::Path;

use serde_json::Value;

/// The residency classes of v2 §1.1 (plus the two assembly roles the workspace needs).
pub const CLASSES: &[&str] = &["core", "streamable", "dev-only", "app", "tool"];

/// The seven labels every contract header carries, in order.
pub const LABELS: &[&str] = &[
    "- **Class:**",
    "- **Purpose:**",
    "- **Non-goals:**",
    "- **Invariants:**",
    "- **Complexity & budget:**",
    "- **Ownership & residency:**",
    "- **Thread-safety & degradation:**",
];

/// The marker that opens a contract header inside the crate's `//!` docs.
pub const MARKER: &str = "# DOCC contract";

/// The DOCC class a package declares in `[package.metadata.docc]`.
pub fn class_of(package: &Value) -> Option<&str> {
    package.get("metadata")?.get("docc")?.get("class")?.as_str()
}

/// The leading `//!` doc block of a source file (inner attributes and blank lines between doc
/// lines are skipped; the first code line ends it).
fn doc_block(entry: &str) -> String {
    let mut block = String::new();
    for line in entry.lines() {
        let t = line.trim();
        if t.starts_with("//!") {
            block.push_str(t);
            block.push('\n');
        } else if t.is_empty() || t.starts_with("#![") {
            continue;
        } else {
            break;
        }
    }
    block
}

/// Check one contract header: the marker must be in the crate's doc block and every label must
/// follow it.
pub fn check_header(entry: &str) -> Result<(), String> {
    let block = doc_block(entry);
    let Some(from) = block.find(MARKER) else {
        return Err(format!("no `//! {MARKER}` header"));
    };
    let header = &block[from..];
    let missing: Vec<&str> = LABELS.iter().copied().filter(|l| !header.contains(l)).collect();
    if missing.is_empty() { Ok(()) } else { Err(format!("incomplete contract header: missing {missing:?}")) }
}

/// The entry file of a package: the library root when it has one, else the binary's `main.rs`.
fn entry_file(package: &Value) -> Option<(String, &'static str)> {
    let targets = package.get("targets")?.as_array()?;
    let has_lib = targets.iter().any(|t| t.get("kind").and_then(Value::as_array).is_some_and(|k| k.iter().any(|v| v.as_str() == Some("lib"))));
    let src = package.get("manifest_path").and_then(Value::as_str).map(Path::new)?.parent()?.join("src");
    let lib = src.join("lib.rs");
    if has_lib && lib.is_file() {
        return Some((lib.to_string_lossy().into_owned(), "lib.rs"));
    }
    let main = src.join("main.rs");
    main.is_file().then(|| (main.to_string_lossy().into_owned(), "main.rs"))
}

/// Run the gate over the workspace: each member's class is declared and valid, its entry file
/// carries a complete contract header. Returns the rows to print; fails with the list of
/// offending crates.
pub fn run(root: &Path) -> Result<Vec<String>, String> {
    let meta = crate::metadata()?;
    let mut rows = Vec::new();
    let mut problems = Vec::new();
    for package in meta.get("packages").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
        let name = package.get("name").and_then(Value::as_str).unwrap_or("?");
        let manifest = package.get("manifest_path").and_then(Value::as_str).map(Path::new);
        if !manifest.is_some_and(|m| m.starts_with(root)) {
            continue;
        }
        let mut class = "-";
        match class_of(package) {
            Some(c) if CLASSES.contains(&c) => class = c,
            Some(other) => problems.push(format!("{name}: unknown class `{other}` (allowed: {})", CLASSES.join(", "))),
            None => problems.push(format!("{name}: add `[package.metadata.docc] class = \"…\"` to Cargo.toml")),
        }
        let mut header = Err("no lib.rs/main.rs".to_string());
        if let Some((path, file)) = entry_file(package) {
            header = std::fs::read_to_string(&path)
                .map_err(|e| format!("{file}: {e}"))
                .and_then(|src| check_header(&src).map_err(|e| format!("{file}: {e}")));
        }
        if let Err(e) = &header {
            problems.push(format!("{name}: {e}"));
        }
        rows.push(format!("{:<26} {:<12} {}", name, class, if header.is_ok() { "ok" } else { "FAIL" }));
    }
    if problems.is_empty() { Ok(rows) } else { Err(format!("DOCC contract check failed:\n  - {}", problems.join("\n  - "))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_complete_header_passes() {
        let src = format!("//! Crate docs.\n//! {MARKER}\n//! {}\n#![forbid(unsafe_code)]\nfn f() {{}}\n", LABELS.join("\n//! "));
        assert_eq!(check_header(&src), Ok(()));
    }

    #[test]
    fn a_missing_marker_or_label_is_reported() {
        assert!(check_header("//! plain docs\nfn f() {}\n").unwrap_err().contains("DOCC contract"));
        let without_budget = format!("//! {MARKER}\n//! {}\nfn f() {{}}\n", LABELS[..4].join("\n//! "));
        let err = check_header(&without_budget).unwrap_err();
        assert!(err.contains("Complexity & budget"), "{err}");
    }

    #[test]
    fn a_header_after_code_does_not_count() {
        let src = format!("//! {MARKER}\n//! {}\nfn f() {{}}\n//! {MARKER}\n", LABELS.join("\n//! "));
        assert!(check_header(&src).is_ok());
        let late = "//! plain\nfn f() {}\n//! {MARKER}\n";
        assert!(check_header(late).is_err());
    }

    #[test]
    fn the_declared_class_must_be_known() {
        let p = serde_json::json!({ "metadata": { "docc": { "class": "core" } } });
        assert_eq!(class_of(&p), Some("core"));
        assert!(CLASSES.contains(&class_of(&p).unwrap_or("")));
        let bad = serde_json::json!({ "metadata": { "docc": { "class": "hot" } } });
        assert!(!CLASSES.contains(&class_of(&bad).unwrap_or("")));
        assert_eq!(class_of(&serde_json::json!({})), None);
    }
}
