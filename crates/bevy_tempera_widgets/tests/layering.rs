//! The crate graph keeps its layers.
//!
//! A module boundary is not enforced by anything; a crate boundary is. This
//! test reads `cargo metadata` and fails if a lower layer grows a normal
//! dependency on a higher one (see docs/design/002-bevy-native-architecture.md).
//!
//! It checks the resolved graph twice: with default features, and with
//! `--all-features`. The second run is what proves an optional integration
//! points the right way: `bevy_tempera`'s `input` and `dock` features may pull in
//! `bevy_tempera_input` and `bevy_tempera_dock`, but neither of those may reach back to
//! `bevy_tempera` or `bevy_tempera_theme` through any feature.

use std::collections::{HashMap, HashSet};
use std::process::Command;

use serde_json::Value;

/// Package name -> names of its normal (non-dev, non-build) dependencies.
fn normal_deps(all_features: bool) -> HashMap<String, HashSet<String>> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut args = vec!["metadata", "--format-version", "1", "--locked"];
    if all_features {
        args.push("--all-features");
    }
    let out = Command::new(cargo)
        .args(args)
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

fn check_layers(all_features: bool) {
    let graph = normal_deps(all_features);
    assert!(
        graph.contains_key("bevy_tempera"),
        "workspace graph not found"
    );

    let rules: [(&str, &[&str]); 5] = [
        (
            "bevy_tempera_widgets",
            &["bevy_tempera_theme", "bevy_tempera"],
        ),
        ("bevy_tempera_tree", &["bevy_tempera_theme", "bevy_tempera"]),
        (
            "bevy_tempera_input",
            &["bevy_tempera_theme", "bevy_tempera"],
        ),
        ("bevy_tempera_dock", &["bevy_tempera_theme", "bevy_tempera"]),
        ("bevy_tempera_theme", &["bevy_tempera"]),
    ];

    let mut violations = Vec::new();
    for (krate, forbidden) in rules {
        let reach = reachable(&graph, krate);
        for f in forbidden {
            if reach.contains(*f) {
                violations.push(format!(
                    "`{krate}` must not depend on `{f}` (all features: {all_features})"
                ));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "layering violated:\n{}",
        violations.join("\n")
    );
}

#[test]
fn layers_only_depend_downwards() {
    check_layers(false);
}

#[test]
fn layers_only_depend_downwards_with_every_feature() {
    check_layers(true);
}

#[test]
fn the_styled_crate_reaches_the_shell_only_through_its_features() {
    // `bevy_tempera` -> `bevy_tempera_input` / `bevy_tempera_dock` exists, but only when the
    // `input` / `dock` feature is on: the default graph must not carry it.
    let default = reachable(&normal_deps(false), "bevy_tempera");
    let all = reachable(&normal_deps(true), "bevy_tempera");
    for krate in ["bevy_tempera_input", "bevy_tempera_dock"] {
        assert!(
            !default.contains(krate),
            "`bevy_tempera` pulls `{krate}` by default"
        );
        assert!(
            all.contains(krate),
            "`bevy_tempera` has no feature that reaches `{krate}`"
        );
    }
}
