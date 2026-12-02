//! The crate graph keeps its layers.
//!
//! A module boundary is not enforced by anything; a crate boundary is. This
//! test reads `cargo metadata` and fails if a lower layer grows a normal
//! dependency on a higher one (see docs/design/002-bevy-native-architecture.md).
//!
//! It checks the *resolved* graph with default features, so an optional,
//! off-by-default integration (`tempera-input`'s `widgets` feature) is not a
//! violation, while enabling it by default would be.

use std::collections::{HashMap, HashSet};
use std::process::Command;

use serde_json::Value;

/// Package name -> names of its normal (non-dev, non-build) dependencies.
fn normal_deps() -> HashMap<String, HashSet<String>> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("run cargo metadata");
    assert!(
        out.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let meta: Value = serde_json::from_slice(&out.stdout).expect("metadata is JSON");

    let names: HashMap<&str, &str> = meta["packages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["id"].as_str().unwrap(), p["name"].as_str().unwrap()))
        .collect();

    meta["resolve"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| {
            let deps = node["deps"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|d| {
                    d["dep_kinds"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|k| k["kind"].is_null())
                })
                .map(|d| names[d["pkg"].as_str().unwrap()].to_string())
                .collect();
            (names[node["id"].as_str().unwrap()].to_string(), deps)
        })
        .collect()
}

/// Everything `root` reaches through normal dependencies.
fn reachable(graph: &HashMap<String, HashSet<String>>, root: &str) -> HashSet<String> {
    let mut seen = HashSet::new();
    let mut stack = vec![root.to_string()];
    while let Some(name) = stack.pop() {
        for dep in graph.get(&name).into_iter().flatten() {
            if seen.insert(dep.clone()) {
                stack.push(dep.clone());
            }
        }
    }
    seen
}

#[test]
fn layers_only_depend_downwards() {
    let graph = normal_deps();
    assert!(graph.contains_key("tempera"), "workspace graph not found");

    let rules: [(&str, &[&str]); 4] = [
        ("tempera-widgets", &["tempera-theme", "tempera"]),
        ("tempera-tree", &["tempera-theme", "tempera"]),
        ("tempera-input", &["tempera-theme", "tempera"]),
        ("tempera-theme", &["tempera"]),
    ];

    let mut violations = Vec::new();
    for (krate, forbidden) in rules {
        let reach = reachable(&graph, krate);
        for f in forbidden {
            if reach.contains(*f) {
                violations.push(format!("`{krate}` must not depend on `{f}`"));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "layering violated:\n{}",
        violations.join("\n")
    );
}
