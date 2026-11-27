//! Every per-bot log line goes through `logline` (sink or its stdout
//! fallback): no raw `println!` / `print!` may appear in the SDK or script
//! sources outside the formatter and test code.

use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn is_test_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
    name.ends_with("_tests.rs") || name == "tests.rs" || path.components().any(|part| part.as_os_str() == "tests")
}

/// Offending stdout writes: `println!`, `print!` (not the `e` stderr
/// forms), `io::stdout()`. Code lines only; `#[cfg(test)]` items skipped.
fn offences(source: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut skip_depth: Option<i64> = None;
    let mut cfg_test_pending = false;
    for (index, line) in source.lines().enumerate() {
        let code = line.trim_start();
        if let Some(depth) = skip_depth.as_mut() {
            *depth += line.matches('{').count() as i64 - line.matches('}').count() as i64;
            if *depth <= 0 {
                skip_depth = None;
            }
            continue;
        }
        if code.starts_with("#[cfg(test)]") {
            cfg_test_pending = true;
            continue;
        }
        if cfg_test_pending {
            if code.starts_with("#[") || code.starts_with("//") {
                continue;
            }
            cfg_test_pending = false;
            let depth = line.matches('{').count() as i64 - line.matches('}').count() as i64;
            if depth > 0 {
                skip_depth = Some(depth);
            }
            continue;
        }
        if code.starts_with("//") {
            continue;
        }
        for needle in ["println!", "print!", "stdout()"] {
            let mut from = 0;
            while let Some(at) = line[from..].find(needle) {
                let start = from + at;
                let prev = line[..start].chars().next_back();
                // `eprintln!` has a letter before; `io::stdout()` / `std::io::stdout()` a colon.
                let word_char = prev.is_some_and(|c| c.is_alphanumeric() || c == '_');
                if needle == "stdout()" {
                    if line[..start].ends_with("io::") || !word_char {
                        found.push((index + 1, line.trim().to_string()));
                    }
                } else if !word_char {
                    found.push((index + 1, line.trim().to_string()));
                }
                from = start + needle.len();
            }
        }
    }
    found
}

#[test]
fn no_println_outside_the_formatter() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    rust_files(&crates.join("sdk/src"), &mut files);
    rust_files(&crates.join("scripts/src"), &mut files);
    assert!(files.len() > 50, "source trees not found");
    let mut bad = Vec::new();
    for path in files {
        if is_test_file(&path) || path.ends_with("sdk/src/logline.rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap_or_default();
        for (line, text) in offences(&source) {
            bad.push(format!("{}:{line}: {text}", path.display()));
        }
    }
    assert!(bad.is_empty(), "stdout bypass of the log format:\n{}", bad.join("\n"));
}

#[test]
fn detector_sees_stdout_writes_and_spares_the_rest() {
    assert_eq!(offences("fn f() {\n    println!(\"x\");\n}").len(), 1);
    assert_eq!(offences("print!(\"x\");").len(), 1);
    assert_eq!(offences("let mut out = std::io::stdout();").len(), 1);
    assert_eq!(offences("let out = io::stdout();").len(), 1);
    assert!(offences("eprintln!(\"x\");\neprint!(\"y\");\n// println!(\"y\")").is_empty());
    // A test module is skipped, the code after it is still checked.
    let source = "fn f() {}\n#[cfg(test)]\nmod t {\n    fn g() { println!(\"x\"); }\n}\nfn h() { println!(\"y\"); }";
    assert_eq!(offences(source), vec![(6, "fn h() { println!(\"y\"); }".to_string())]);
}
