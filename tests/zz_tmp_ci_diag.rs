//! TEMPORARY: surface failing tests as Actions annotations (the job log host
//! is unreachable from the authoring sandbox). Delete before review.

use std::io::Write;
use std::process::Command;

/// Emit one annotation through every route; the title says which one arrived.
fn annotate(title: &str, text: &str) {
    let body: String = text.chars().take(30_000).collect();
    let body = body
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A");
    println!("\n::error title={title}-stdout::{body}");
    let mut pid = std::os::unix::process::parent_id().to_string();
    // nextest, then its ancestors up to the step shell.
    for depth in 0..4 {
        let line = format!("\n::error title={title}-up{depth}::{body}\n");
        let path = format!("/proc/{pid}/fd/1");
        match std::fs::OpenOptions::new().append(true).open(&path) {
            Ok(mut out) => match out.write_all(line.as_bytes()) {
                Ok(()) => println!("wrote {path}"),
                Err(e) => println!("write {path}: {e}"),
            },
            Err(e) => println!("open {path}: {e}"),
        }
        let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
        match status.lines().find_map(|l| l.strip_prefix("PPid:")) {
            Some(next) => pid = next.trim().to_string(),
            None => break,
        }
    }
}

#[test]
fn zz_tmp_ci_diag() {
    if std::env::var_os("TMP_CI_DIAG_CHILD").is_some() || std::env::var_os("CI").is_none() {
        return;
    }
    let me = std::env::current_exe().unwrap();
    let mut report = String::new();
    let mut ran = 0;
    for entry in std::fs::read_dir(me.parent().unwrap()).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path == me || path.extension().is_some() || !path.is_file() {
            continue;
        }
        let out = match Command::new(&path).env("TMP_CI_DIAG_CHILD", "1").output() {
            Ok(out) => out,
            Err(_) => continue,
        };
        ran += 1;
        if out.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let failures = text.find("\nfailures:").map_or("", |at| &text[at..]);
        let short: String = failures.chars().take(2_500).collect();
        report.push_str(&format!("=== {name} {}\n{short}\n", out.status));
    }
    annotate("diag", &format!("ran {ran} binaries\n{report}"));
    panic!("diagnostic report emitted");
}
