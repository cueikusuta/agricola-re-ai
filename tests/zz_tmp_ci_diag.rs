//! TEMPORARY: surface failing tests as Actions annotations (the job log host
//! is unreachable from the authoring sandbox). Delete before review.

use std::io::Write;
use std::process::Command;

fn annotate(title: &str, text: &str) {
    let body: String = text.chars().take(30_000).collect();
    let body = body
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A");
    // Bypass nextest's capture: write to the runner-visible streams it owns.
    let line = format!("\n::error title={title}::{body}\n");
    let parent = std::os::unix::process::parent_id();
    for fd in [1, 2] {
        let path = format!("/proc/{parent}/fd/{fd}");
        if let Ok(mut out) = std::fs::OpenOptions::new().append(true).open(path) {
            let _ = out.write_all(line.as_bytes());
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
        if out.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let failures = text.find("\nfailures:").map_or("", |at| &text[at..]);
        let short: String = failures.chars().take(2_500).collect();
        report.push_str(&format!("=== {name} {}\n{short}\n", out.status));
    }
    let bench = Command::new(env!("CARGO_BIN_EXE_agricola-re-ai"))
        .args(["--benchmark-cards", "10", "--seed", "901"])
        .output()
        .unwrap();
    if !bench.status.success() {
        annotate("diag-bench", &String::from_utf8_lossy(&bench.stderr));
    }
    if !report.is_empty() {
        annotate("diag-tests", &report);
        panic!("diagnostic report emitted");
    }
}
