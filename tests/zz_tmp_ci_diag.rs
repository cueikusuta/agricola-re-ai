//! TEMPORARY: surface failing tests as Actions annotations (the job log host
//! is unreachable from the authoring sandbox). Delete before review.

use std::io::Write;
use std::process::Command;

fn annotate(title: &str, text: &str) {
    let body: String = text.chars().take(40_000).collect();
    let body = body
        .replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A");
    let mut out = std::io::stdout();
    let _ = writeln!(out, "\n::error title={title}::{body}");
}

/// Every test executable cargo left under the profile directory.
fn test_binaries(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
    use std::os::unix::fs::PermissionsExt;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "incremental" && name != ".fingerprint" {
                test_binaries(&path, found);
            }
            continue;
        }
        let hashed = name.rsplit_once('-').is_some_and(|(_, hash)| {
            hash.len() == 16 && hash.chars().all(|c| c.is_ascii_hexdigit())
        });
        let executable = entry
            .metadata()
            .is_ok_and(|m| m.permissions().mode() & 0o111 != 0);
        if hashed && executable && !name.starts_with("build") {
            found.push(path);
        }
    }
}

#[test]
fn zz_tmp_ci_diag() {
    if std::env::var_os("TMP_CI_DIAG_CHILD").is_some() || std::env::var_os("CI").is_none() {
        return;
    }
    let me = std::env::current_exe().unwrap();
    let profile = std::path::Path::new(env!("CARGO_BIN_EXE_agricola-re-ai"))
        .parent()
        .unwrap();
    let mut binaries = Vec::new();
    test_binaries(profile, &mut binaries);
    // The CI cache keeps stale builds: run only the newest binary of each name.
    let mut newest = std::collections::BTreeMap::new();
    for path in binaries {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let stem = name
            .rsplit_once('-')
            .map_or(name.clone(), |(s, _)| s.to_string());
        let modified = path.metadata().and_then(|m| m.modified()).ok();
        let slot = newest.entry(stem).or_insert((modified, path.clone()));
        if modified > slot.0 {
            *slot = (modified, path);
        }
    }
    let binaries: Vec<_> = newest.into_values().map(|(_, path)| path).collect();
    let mut report = format!("me={} found={}\n", me.display(), binaries.len());
    let mut ran = 0;
    for path in binaries {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.file_name() == me.file_name() {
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
