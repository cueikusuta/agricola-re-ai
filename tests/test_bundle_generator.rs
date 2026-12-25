//! Run the same discovery and source generation as build.rs on isolated test trees.

#[path = "../tests_harness/bundle_generator.rs"]
mod bundle_generator;

use self::bundle_generator::{
    fnv1a, generate_test_bundles, test_bundle_index, STANDALONE_TESTS, TEST_BUNDLE_COUNT,
};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "agricola-bundles-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let fixture = Self(root);
        fs::create_dir(fixture.0.join("tests")).unwrap();
        fixture
    }

    fn add(&self, stem: &str) {
        fs::write(self.0.join(format!("tests/{stem}.rs")), "").unwrap();
    }

    fn entry(&self, stem: &str, module: &str) -> String {
        let root = self.0.to_str().unwrap().replace('\\', "/");
        format!("#[path = \"{root}/tests/{stem}.rs\"]\nmod r#{module};\n")
    }

    fn generate(&self) -> Vec<String> {
        generate_test_bundles(&self.0.join("tests"), &self.0);
        (0..TEST_BUNDLE_COUNT)
            .map(|i| fs::read_to_string(self.0.join(format!("tests_bundle_{i}.rs"))).unwrap())
            .collect()
    }

    fn expect_panic(&self, fragments: &[&str]) {
        let error = std::panic::catch_unwind(|| self.generate()).unwrap_err();
        let message = error.downcast_ref::<String>().unwrap();
        for fragment in fragments {
            assert!(
                message.contains(fragment),
                "missing {fragment:?} in {message:?}"
            );
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn fnv1a_64_vectors_and_bucket_reduction() {
    for (stem, hash) in [
        ("", 0xcbf29ce484222325_u64),
        ("a", 0xaf63dc4c8601ec8c),
        ("foobar", 0x85944171f73967e8),
        ("hello", 0xa430d84680aabd0b),
        ("パン", 0x2001296747f75795),
    ] {
        assert_eq!(fnv1a(stem), hash);
        assert_eq!(
            test_bundle_index(stem),
            (hash % TEST_BUNDLE_COUNT as u64) as usize
        );
    }
}

#[test]
fn emits_only_bundled_sources_once_in_stem_order() {
    let fixture = Fixture::new();
    for stem in STANDALONE_TESTS {
        fixture.add(stem);
    }
    fs::write(fixture.0.join("tests/ignored.py"), "").unwrap();
    fs::create_dir(fixture.0.join("tests/directory.rs")).unwrap();
    let sources = [
        ("1foo", "_1foo"),
        ("alpha", "alpha"),
        ("bar", "bar"),
        ("foo-bar", "foo_bar"),
        ("type", "type"),
        ("zeta", "zeta"),
    ];
    for (stem, _) in sources.iter().rev() {
        fixture.add(stem);
    }
    let mut expected = vec![String::new(); TEST_BUNDLE_COUNT];
    for (stem, module) in sources {
        expected[test_bundle_index(stem)].push_str(&fixture.entry(stem, module));
    }
    assert_eq!(fixture.generate(), expected);
    assert_eq!(fixture.generate(), expected);
}

#[test]
fn inserting_a_source_changes_only_its_own_bundle() {
    let fixture = Fixture::new();
    for stem in ["a", "type", "bar", "zeta", "alpha"] {
        fixture.add(stem);
    }
    let mut expected = fixture.generate();
    let added = "000_synthetic_bundle_probe";
    fixture.add(added);
    expected[test_bundle_index(added)]
        .insert_str(0, &fixture.entry(added, "_000_synthetic_bundle_probe"));
    assert_eq!(fixture.generate(), expected);
}

#[test]
fn rejects_module_collisions_even_across_bundles() {
    for (first, second) in [("foo-bar", "foo_bar"), ("1foo", "_1foo")] {
        assert_ne!(test_bundle_index(first), test_bundle_index(second));
        let fixture = Fixture::new();
        fixture.add(first);
        fixture.add(second);
        fixture.expect_panic(&[
            &format!("tests/{first}.rs"),
            &format!("tests/{second}.rs"),
            "both map to module",
            "rename",
        ]);
    }
}

#[test]
fn rejects_reserved_raw_identifiers_after_sanitizing() {
    for stem in ["-", "_", "crate", "self", "Self", "super"] {
        let fixture = Fixture::new();
        fixture.add(stem);
        fixture.expect_panic(&[
            &format!("tests/{stem}.rs"),
            "reserved raw identifier",
            "rename",
        ]);
    }
}
