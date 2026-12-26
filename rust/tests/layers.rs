//! No module uses one that lies above it, and none reaches past the `mod.rs` of another.

use std::fs;
use std::path::{Path, PathBuf};

/// From the bottom to the top. A module may use those before it.
const LAYERS: [&str; 12] = [
    "vocab",
    "queue",
    "calls",
    "conversation",
    "packed",
    "storage",
    "protocol",
    "session",
    "core",
    "host",
    "wire",
    "kernel",
];

fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, found);
        } else if path.extension().is_some_and(|end| end == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn every_module_uses_only_what_lies_below_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/creature");
    let folders = fs::read_dir(&root)
        .unwrap()
        .filter(|one| one.as_ref().unwrap().path().is_dir());
    assert_eq!(folders.count(), LAYERS.len(), "a folder without a layer");
    let mut seen = 0;
    for (at, layer) in LAYERS.iter().enumerate() {
        let mut found = Vec::new();
        files(&root.join(layer), &mut found);
        for path in found {
            let text = fs::read_to_string(&path).unwrap();
            for used in text.split("crate::creature::").skip(1) {
                let name = |text: &str| -> String {
                    text.chars()
                        .take_while(|one| one.is_alphanumeric() || *one == '_')
                        .collect()
                };
                let part = name(used);
                let Some(below) = LAYERS.iter().position(|one| *one == part) else {
                    panic!("{}: what is crate::{part}?", path.display());
                };
                assert!(below <= at, "{}: {layer} uses {part}", path.display());
                let inside = name(used[part.len()..].trim_start_matches("::"));
                // Some systems find `line.rs` under the name of the struct `Line`.
                let is_file = inside.chars().all(|one| !one.is_uppercase())
                    && root.join(&part).join(format!("{inside}.rs")).exists();
                // The bindings of the parts and the test contents are for all of them.
                let is_open =
                    below == at || ["testing", "names", "read", "write", ""].contains(&&*inside);
                assert!(!is_file || is_open, "{}: past the mod.rs of {part}", path.display());
                seen += 1;
            }
        }
    }
    assert!(seen > 40, "it looked at the wrong place");
    let mut log = Vec::new();
    files(&root.join("session/log"), &mut log);
    for path in log {
        let text = fs::read_to_string(&path).unwrap();
        for other in [
            "crate::creature::protocol",
            "crate::creature::conversation",
            "agent::",
        ] {
            assert!(!text.contains(other), "{}: the log knows {other}", path.display());
        }
    }
}
