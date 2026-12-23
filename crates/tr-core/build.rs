//! Landed-feature anchor check, run at build time.
//!
//! Several agents merge into `main` at once and some of those merges are
//! wholesale (a tree rebuilt from one side), which silently deletes another
//! agent's landed work — this has eaten BUG-21 twice and the whole
//! `worldgen/dungeon_features.rs` twice. `anchors.txt` at the repo root lists
//! one (file, marker, feature) row per landed feature; this script fails the
//! build with the exact names when one disappears, so the loss cannot ship.
//!
//! The same rows are checked by `crates/tr-app/tests/main_anchors.rs`. To skip
//! the check for a one-off experiment set `TR_SKIP_ANCHORS=1`.
//!
//! When an anchor legitimately disappears because the feature was replaced,
//! update the row in `anchors.txt` in the same commit. Never just delete rows.

use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest
        .parent()
        .and_then(Path::parent)
        .expect("crates/<crate> sits two levels under the repo root")
        .to_path_buf();
    let list_path = root.join("anchors.txt");
    println!("cargo:rerun-if-changed={}", list_path.display());
    println!("cargo:rerun-if-env-changed=TR_SKIP_ANCHORS");
    // AUDIT 4 c27208: only the documented `TR_SKIP_ANCHORS=1` skips the check —
    // any other value (`0`, empty, `false`) must not silently disarm the tripwire.
    match std::env::var("TR_SKIP_ANCHORS") {
        Ok(v) if v == "1" => return,
        Ok(v) if !v.is_empty() => {
            println!(
                "cargo:warning=TR_SKIP_ANCHORS={v:?} is not \"1\"; the anchor check still runs"
            );
        }
        _ => {}
    }
    let Ok(list) = std::fs::read_to_string(&list_path) else {
        panic!(
            "anchors.txt is missing at {} — the lossy-merge tripwire cannot arm; \
             re-land the file (or set TR_SKIP_ANCHORS=1 for a one-off)",
            list_path.display()
        );
    };
    // Watch every file the list mentions, so editing one re-runs the check.
    let mut missing = Vec::new();
    let mut rows = 0usize;
    for line in list.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        rows += 1;
        let mut parts = line.splitn(3, '|');
        let (Some(path), Some(marker), Some(feature)) =
            (parts.next(), parts.next(), parts.next())
        else {
            missing.push(format!("malformed anchors.txt row: {line}"));
            continue;
        };
        // Trim the marker too: `path`/`feature` are trimmed, and a row authored
        // with spaces around the separators (`a.rs | fn x | feature`) would
        // otherwise search for " fn x " and report the row missing forever.
        let marker = marker.trim();
        // AUDIT 3 c2944 (a13-225): an empty marker makes `text.contains("")`
        // always true, so the row can never catch a loss of its flags. Reject
        // it as malformed exactly like `crates/tr-app/tests/main_anchors.rs`.
        if marker.is_empty() {
            missing.push(format!("malformed anchors.txt row (empty marker): {line}"));
            continue;
        }
        let file = root.join(path.trim());
        println!("cargo:rerun-if-changed={}", file.display());
        match std::fs::read_to_string(&file) {
            Ok(text) => {
                if !text.contains(marker) {
                    missing.push(format!(
                        "{}: {} no longer contains {:?}",
                        feature.trim(),
                        path.trim(),
                        marker
                    ));
                }
            }
            Err(_) => missing.push(format!(
                "{}: {} is gone entirely",
                feature.trim(),
                path.trim()
            )),
        }
    }
    // AUDIT 4 c27211: same non-empty-list floor as
    // `crates/tr-app/tests/main_anchors.rs` (`rows >= 10`): an empty or
    // truncated anchors.txt must fail the build too, not only the test.
    assert!(rows >= 10, "the anchor list carries the landed features ({rows})");
    if !missing.is_empty() {
        panic!(
            "a merge dropped landed work (the lossy-merge failure mode).\n\
             If this was you: re-land the feature (see AGENTS.md step 6) — do not \
             delete the row from anchors.txt.\n  - {}",
            missing.join("\n  - ")
        );
    }
}
