//! Integration test discovery shared by build.rs and its fixture tests.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub(super) const TEST_BUNDLE_COUNT: usize = 4;

// Targets kept as standalone [[test]] entries in Cargo.toml (m8-evidence.yml,
// card_scenarios, and data/bga-card-specs targeted tests).
pub(super) const STANDALONE_TESTS: &[&str] = &[
    "a006_storage_barn",
    "b048_forest_stone",
    "card_scenarios",
    "ch02_b_onplay_simple",
    "ch03_onplay_per_count",
    "ch07_animal_holding_contracts",
    "e078_sleight_of_hand_activation",
    "e144_wares_salesman_choice",
    "eval_harness_smoke",
    "farm_buildings",
    "harvest_feeding",
    "integration_acceptance",
    "legal_invariants",
    "m1_final_acceptance",
    "m8_eval_reproducibility",
    "m8_legal_detail_api",
    "m8_mcts_repro",
    "m8_observation_noninterference",
    "official_improvements",
    "round_additional",
    "rule_regressions",
    "scoring_categories",
    "variant_action_matrix",
];

// FNV-1a over the UTF-8 stem keeps membership independent of scan order,
// checkout path, and host word size. Reduce before converting to usize.
pub(super) fn fnv1a(stem: &str) -> u64 {
    const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
    const FNV_PRIME: u64 = 0x100000001b3;

    let mut hash = FNV_OFFSET_BASIS;
    for &byte in stem.as_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub(super) fn test_bundle_index(stem: &str) -> usize {
    (fnv1a(stem) % TEST_BUNDLE_COUNT as u64) as usize
}

fn sanitize_mod_name(stem: &str) -> String {
    let mut out = String::with_capacity(stem.len());
    for ch in stem.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    if out.is_empty() || out.as_bytes()[0].is_ascii_digit() {
        out.insert(0, '_');
    }
    out
}

pub(super) fn write_if_changed(path: &Path, content: &str) {
    if let Ok(existing) = fs::read_to_string(path) {
        if existing == content {
            return;
        }
    }
    fs::write(path, content).unwrap_or_else(|e| panic!("failed to write {}: {e}", path.display()));
}

pub(super) fn generate_test_bundles(tests_dir: &Path, out_dir: &Path) {
    let mut entries: Vec<(String, std::path::PathBuf)> = Vec::new();
    for entry in fs::read_dir(tests_dir).expect("failed to read tests/") {
        let entry = entry.expect("failed to read tests/ entry");
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") || !path.is_file() {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("non-utf8 test filename")
            .to_owned();
        if STANDALONE_TESTS.contains(&stem.as_str()) {
            continue;
        }
        entries.push((stem, path));
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let mut buckets: Vec<String> = vec![String::new(); TEST_BUNDLE_COUNT];
    let mut module_stems = BTreeMap::new();
    for (stem, path) in &entries {
        let mod_name = sanitize_mod_name(stem);
        if matches!(mod_name.as_str(), "_" | "crate" | "self" | "Self" | "super") {
            panic!(
                "tests/{stem}.rs maps to reserved raw identifier r#{mod_name}; rename the test file"
            );
        }
        if let Some(previous) = module_stems.insert(mod_name.clone(), stem) {
            panic!(
                "tests/{previous}.rs and tests/{stem}.rs both map to module r#{mod_name}; \
                 rename one of the test files"
            );
        }
        let escaped = path.to_string_lossy().replace('\\', "/");
        let bucket = &mut buckets[test_bundle_index(stem)];
        bucket.push_str("#[path = \"");
        bucket.push_str(&escaped);
        bucket.push_str("\"]\nmod r#");
        bucket.push_str(&mod_name);
        bucket.push_str(";\n");
    }

    for (i, content) in buckets.iter().enumerate() {
        write_if_changed(&out_dir.join(format!("tests_bundle_{i}.rs")), content);
    }
}
