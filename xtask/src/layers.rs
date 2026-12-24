//! `check-layers`: checks the dependency layers between the workspace crates.
//!
//! The rules are constant tables at the top of the file. Do not tighten or loosen them to
//! make the check pass: a real violation is fixed in the code, or explicitly discussed.
//!
//! Dependencies come from the resolved graph (`cargo metadata`), so optional dependencies
//! only appear when enabled. Dev-dependencies are ignored.

use std::collections::{HashMap, HashSet};
use std::process::ExitCode;

use serde_json::Value;

use crate::{cargo, root_command};

/// Level of each crate, without the `mixtape-` prefix. An internal dependency must point to
/// a lower or equal level. A `mixtape-*` package missing from here is a violation.
const LAYERS: &[(&str, u8)] = &[
    ("core", 0),
    ("i18n", 0),
    ("theme", 0),
    ("motion", 0),
    ("platform", 1),
    ("audio", 2),
    ("lyrics", 2),
    ("userdata", 2),
    ("share", 2),
    ("p2p", 3),
    ("provider", 3),
    ("provider-spotify", 3),
    ("provider-ytmusic", 3),
    ("provider-soundcloud", 3),
    ("provider-applemusic", 3),
    ("provider-deezer", 3),
    ("provider-tidal", 3),
    ("ui", 4),
    ("engine", 4),
    ("app", 5),
    ("desktop", 5),
    ("app-desktop", 6),
    ("app-web", 6),
    ("app-tauri", 6),
    ("installer", 6),
];

/// Rule 2: crates at level <= 2 and `ui` must stay buildable for wasm.
const PORTABLE_MAX_LEVEL: u8 = 2;
const PORTABLE_EXTRA: &str = "ui";
/// Forbidden native dependencies, direct and unconditional (no `target`).
const PORTABLE_FORBIDDEN: &[&str] = &["tokio", "iroh", "ureq", "cpal", "keyring", "mio"];

/// Rule 3: entry points, which no crate may depend on (normal and build dependencies).
const ENTRY_POINTS: &[&str] = &["app-desktop", "app-web", "app-tauri", "installer"];

/// Rule 4: forbidden external dependencies, direct and unconditional, for `app`.
/// Known exception (seam of phase B): `app` still depends on `desktop`, `p2p` and
/// `provider-*`. These internal links are tolerated and not checked here.
const APP_FORBIDDEN: &[&str] = &["iroh", "ureq", "keyring", "cpal"];

const R1: &str = "rule 1 (dependency direction)";
const R2: &str = "rule 2 (wasm-portable crate: no unconditional native dependency)";
const R3: &str = "rule 3 (no crate depends on an entry point)";
const R4: &str = "rule 4 (app: no direct dependency on iroh, ureq, keyring, cpal)";

pub fn run() -> Result<ExitCode, String> {
    let meta = metadata()?;
    let nodes = read_graph(&meta)?;
    let violations = check(&nodes);

    if violations.is_empty() {
        println!("Layers: OK ({} crates analyzed, rules 1 to 4 respected).", nodes.len());
        return Ok(ExitCode::SUCCESS);
    }

    println!("Layer violations ({}):", violations.len());
    for v in &violations {
        match &v.dep {
            Some(dep) => println!("- {} -> {dep}", v.krate),
            None => println!("- {}", v.krate),
        }
        println!("    {}: {}", v.rule, v.detail);
    }
    Ok(ExitCode::FAILURE)
}

struct Violation {
    krate: String,
    dep: Option<String>,
    rule: &'static str,
    detail: String,
}

/// A normal or build dependency of a workspace member.
struct Dep {
    name: String,
    /// True if the dependency is another workspace member.
    internal: bool,
    /// True if one of its normal declarations is not conditioned on a target.
    unconditioned: bool,
}

struct Node {
    name: String,
    deps: Vec<Dep>,
}

fn metadata() -> Result<Value, String> {
    let output = root_command(cargo())
        .args(["metadata", "--format-version", "1"])
        .output()
        .map_err(|e| format!("could not run cargo metadata: {e}"))?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        return Err(format!("cargo metadata failed: {}", error.trim()));
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("invalid cargo metadata output: {e}"))
}

/// Extracts the workspace members and their normal and build dependencies.
fn read_graph(meta: &Value) -> Result<Vec<Node>, String> {
    let packages = meta["packages"].as_array().ok_or("metadata: `packages` missing")?;
    let names: HashMap<&str, &str> = packages
        .iter()
        .filter_map(|p| Some((p["id"].as_str()?, p["name"].as_str()?)))
        .collect();
    let members: HashSet<&str> = meta["workspace_members"]
        .as_array()
        .ok_or("metadata: `workspace_members` missing")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let resolution = meta["resolve"]["nodes"]
        .as_array()
        .ok_or("metadata: `resolve` missing (do not use --no-deps)")?;

    let mut nodes = Vec::new();
    for node in resolution {
        let Some(id) = node["id"].as_str().filter(|id| members.contains(id)) else {
            continue;
        };
        let name = names.get(id).copied().unwrap_or(id).to_owned();
        let mut deps = Vec::new();
        for dep in node["deps"].as_array().into_iter().flatten() {
            let Some(pkg) = dep["pkg"].as_str() else { continue };
            let mut normal = false;
            let mut unconditioned = false;
            for kind in dep["dep_kinds"].as_array().into_iter().flatten() {
                // `kind` absent or `build`: normal or build dependency. `dev` is ignored.
                if kind["kind"].is_null() || kind["kind"].as_str() == Some("build") {
                    normal = true;
                    unconditioned |= kind["target"].is_null();
                }
            }
            if normal {
                deps.push(Dep {
                    name: names.get(pkg).copied().unwrap_or(pkg).to_owned(),
                    internal: members.contains(pkg),
                    unconditioned,
                });
            }
        }
        nodes.push(Node { name, deps });
    }
    Ok(nodes)
}

fn short(name: &str) -> Option<&str> {
    name.strip_prefix("mixtape-")
}

fn level_of(short_name: &str) -> Option<u8> {
    LAYERS.iter().find(|(n, _)| *n == short_name).map(|(_, l)| *l)
}

fn is_portable(short_name: &str) -> bool {
    level_of(short_name).is_some_and(|l| l <= PORTABLE_MAX_LEVEL) || short_name == PORTABLE_EXTRA
}

fn check(nodes: &[Node]) -> Vec<Violation> {
    let mut out = Vec::new();
    for node in nodes {
        // Out of scope: packages that are not `mixtape-*` (e.g. xtask).
        let Some(me) = short(&node.name) else { continue };
        let my_level = level_of(me);
        if my_level.is_none() {
            out.push(Violation {
                krate: node.name.clone(),
                dep: None,
                rule: R1,
                detail: "crate not classified: add it to LAYERS in xtask/src/layers.rs".into(),
            });
        }

        for dep in &node.deps {
            // Rule 1: an internal dependency never climbs a layer.
            if dep.internal
                && let Some(other) = short(&dep.name)
            {
                match (my_level, level_of(other)) {
                    (Some(a), Some(b)) if b > a => out.push(Violation {
                        krate: node.name.clone(),
                        dep: Some(dep.name.clone()),
                        rule: R1,
                        detail: format!("dependency on a higher layer (L{a} -> L{b})"),
                    }),
                    (_, None) => out.push(Violation {
                        krate: node.name.clone(),
                        dep: Some(dep.name.clone()),
                        rule: R1,
                        detail: "dependency on an unclassified crate".into(),
                    }),
                    _ => {}
                }
            }

            // Rule 2: wasm-portable crates, with no unconditional native dependency.
            if is_portable(me)
                && dep.unconditioned
                && PORTABLE_FORBIDDEN.contains(&dep.name.as_str())
            {
                out.push(Violation {
                    krate: node.name.clone(),
                    dep: Some(dep.name.clone()),
                    rule: R2,
                    detail: "native dependency forbidden in a wasm-portable crate".into(),
                });
            }

            // Rule 3: nobody depends on an entry point.
            if dep.internal && short(&dep.name).is_some_and(|s| ENTRY_POINTS.contains(&s)) {
                out.push(Violation {
                    krate: node.name.clone(),
                    dep: Some(dep.name.clone()),
                    rule: R3,
                    detail: "depends on an entry point".into(),
                });
            }

            // Rule 4: `app` does not directly pull in the transport's native dependencies.
            if me == "app" && dep.unconditioned && APP_FORBIDDEN.contains(&dep.name.as_str()) {
                out.push(Violation {
                    krate: node.name.clone(),
                    dep: Some(dep.name.clone()),
                    rule: R4,
                    detail: "direct dependency forbidden in `app`".into(),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dep(
        name: &str,
        internal: bool,
        unconditioned: bool,
    ) -> Dep {
        Dep { name: name.into(), internal, unconditioned }
    }

    #[test]
    fn detects_each_rule() {
        let nodes = vec![
            // Rule 1: L2 depends on L4.
            Node {
                name: "mixtape-audio".into(),
                deps: vec![dep("mixtape-ui", true, true)],
            },
            // Rule 2: wasm-portable crate with an unconditional native dependency.
            Node {
                name: "mixtape-ui".into(),
                deps: vec![dep("tokio", false, true)],
            },
            // Rule 3: dependency on an entry point.
            Node {
                name: "mixtape-core".into(),
                deps: vec![dep("mixtape-installer", true, false)],
            },
            // Rule 4: `app` directly pulls in iroh.
            Node {
                name: "mixtape-app".into(),
                deps: vec![dep("iroh", false, true)],
            },
            // Unclassified.
            Node { name: "mixtape-new".into(), deps: vec![] },
        ];
        let violations = check(&nodes);
        let rules: Vec<&str> = violations.iter().map(|v| v.rule).collect();
        assert!(rules.contains(&R1));
        assert!(rules.contains(&R2));
        assert!(rules.contains(&R3));
        assert!(rules.contains(&R4));
        assert_eq!(violations.len(), 6, "1 upward dependency, 1 unclassified, 4 rules");
    }

    #[test]
    fn ignores_conditional_dependencies_and_real_links() {
        let nodes = vec![
            Node {
                name: "mixtape-ui".into(),
                deps: vec![dep("ureq", false, false), dep("mixtape-core", true, true)],
            },
            Node {
                name: "mixtape-app".into(),
                deps: vec![dep("mixtape-desktop", true, true), dep("mixtape-p2p", true, true)],
            },
        ];
        assert!(check(&nodes).is_empty());
    }
}
