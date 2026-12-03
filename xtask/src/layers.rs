//! `check-layers` : contrôle des couches de dépendances entre les crates du workspace.
//!
//! Les règles sont des tableaux constants en tête de fichier. Ne pas les durcir ni les
//! assouplir pour faire passer le contrôle : une violation réelle se corrige dans le code,
//! ou se discute explicitement.
//!
//! Les dépendances viennent du graphe résolu (`cargo metadata`), donc les dépendances
//! optionnelles n'apparaissent que si elles sont activées. Les dev-dependencies sont ignorées.

use std::collections::{HashMap, HashSet};
use std::process::ExitCode;

use serde_json::Value;

use crate::{cargo, root_command};

/// Niveau de chaque crate, sans le préfixe `mixtape-`. Une dépendance interne doit aller
/// vers un niveau inférieur ou égal. Un package `mixtape-*` absent d'ici est une violation.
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
    ("app", 5),
    ("desktop", 5),
    ("app-desktop", 6),
    ("app-web", 6),
    ("installer", 6),
];

/// Règle 2 : les crates de niveau <= 2 et `ui` doivent rester compilables en wasm.
const PORTABLE_MAX_LEVEL: u8 = 2;
const PORTABLE_EXTRA: &str = "ui";
/// Dépendances natives interdites, directes et non conditionnées (`target` absent).
const PORTABLE_FORBIDDEN: &[&str] = &["tokio", "iroh", "ureq", "cpal", "keyring", "mio"];

/// Règle 3 : points d'entrée, dont aucun crate ne doit dépendre (dépendances normales et build).
const ENTRY_POINTS: &[&str] = &["app-desktop", "app-web", "installer"];

/// Règle 4 : dépendances externes interdites, directes et non conditionnées, pour `app`.
/// Exception connue (couture de la phase B) : `app` dépend encore de `desktop`, `p2p` et
/// `provider-*`. Ces liens internes sont tolérés et ne sont pas contrôlés ici.
const APP_FORBIDDEN: &[&str] = &["iroh", "ureq", "keyring", "cpal"];

const R1: &str = "règle 1 (sens des dépendances)";
const R2: &str = "règle 2 (crate portable wasm : pas de dépendance native non conditionnée)";
const R3: &str = "règle 3 (aucun crate ne dépend d'un point d'entrée)";
const R4: &str = "règle 4 (app : pas de dépendance directe à iroh, ureq, keyring, cpal)";

pub fn run() -> Result<ExitCode, String> {
    let meta = metadata()?;
    let nodes = read_graph(&meta)?;
    let violations = check(&nodes);

    if violations.is_empty() {
        println!("Couches : OK ({} crates analysés, règles 1 à 4 respectées).", nodes.len());
        return Ok(ExitCode::SUCCESS);
    }

    println!("Violations des couches ({}) :", violations.len());
    for v in &violations {
        match &v.dep {
            Some(dep) => println!("- {} -> {dep}", v.krate),
            None => println!("- {}", v.krate),
        }
        println!("    {} : {}", v.rule, v.detail);
    }
    Ok(ExitCode::FAILURE)
}

struct Violation {
    krate: String,
    dep: Option<String>,
    rule: &'static str,
    detail: String,
}

/// Une dépendance normale ou de build d'un membre du workspace.
struct Dep {
    name: String,
    /// Vrai si la dépendance est un autre membre du workspace.
    internal: bool,
    /// Vrai si une de ses déclarations normales n'est pas conditionnée par une cible.
    unconditioned: bool,
}

struct Node {
    name: String,
    deps: Vec<Dep>,
}

fn metadata() -> Result<Value, String> {
    let sortie = root_command(cargo())
        .args(["metadata", "--format-version", "1"])
        .output()
        .map_err(|e| format!("impossible de lancer cargo metadata : {e}"))?;
    if !sortie.status.success() {
        let erreur = String::from_utf8_lossy(&sortie.stderr);
        return Err(format!("cargo metadata a échoué : {}", erreur.trim()));
    }
    serde_json::from_slice(&sortie.stdout).map_err(|e| format!("sortie de cargo metadata : {e}"))
}

/// Extrait les membres du workspace et leurs dépendances normales et de build.
fn read_graph(meta: &Value) -> Result<Vec<Node>, String> {
    let packages = meta["packages"].as_array().ok_or("metadata : `packages` absent")?;
    let noms: HashMap<&str, &str> = packages
        .iter()
        .filter_map(|p| Some((p["id"].as_str()?, p["name"].as_str()?)))
        .collect();
    let membres: HashSet<&str> = meta["workspace_members"]
        .as_array()
        .ok_or("metadata : `workspace_members` absent")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let resolution = meta["resolve"]["nodes"]
        .as_array()
        .ok_or("metadata : `resolve` absent (ne pas utiliser --no-deps)")?;

    let mut nodes = Vec::new();
    for node in resolution {
        let Some(id) = node["id"].as_str().filter(|id| membres.contains(id)) else {
            continue;
        };
        let name = noms.get(id).copied().unwrap_or(id).to_owned();
        let mut deps = Vec::new();
        for dep in node["deps"].as_array().into_iter().flatten() {
            let Some(pkg) = dep["pkg"].as_str() else { continue };
            let mut normal = false;
            let mut unconditioned = false;
            for kind in dep["dep_kinds"].as_array().into_iter().flatten() {
                // `kind` absent ou `build` : dépendance normale ou de build. `dev` est ignoré.
                if kind["kind"].is_null() || kind["kind"].as_str() == Some("build") {
                    normal = true;
                    unconditioned |= kind["target"].is_null();
                }
            }
            if normal {
                deps.push(Dep {
                    name: noms.get(pkg).copied().unwrap_or(pkg).to_owned(),
                    internal: membres.contains(pkg),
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
        // Hors périmètre : les packages qui ne sont pas `mixtape-*` (ex. xtask).
        let Some(me) = short(&node.name) else { continue };
        let my_level = level_of(me);
        if my_level.is_none() {
            out.push(Violation {
                krate: node.name.clone(),
                dep: None,
                rule: R1,
                detail: "crate non classé : l'ajouter à LAYERS dans xtask/src/layers.rs".into(),
            });
        }

        for dep in &node.deps {
            // Règle 1 : une dépendance interne ne monte jamais de couche.
            if dep.internal
                && let Some(other) = short(&dep.name)
            {
                match (my_level, level_of(other)) {
                    (Some(a), Some(b)) if b > a => out.push(Violation {
                        krate: node.name.clone(),
                        dep: Some(dep.name.clone()),
                        rule: R1,
                        detail: format!("dépendance vers une couche supérieure (L{a} -> L{b})"),
                    }),
                    (_, None) => out.push(Violation {
                        krate: node.name.clone(),
                        dep: Some(dep.name.clone()),
                        rule: R1,
                        detail: "dépendance vers un crate non classé".into(),
                    }),
                    _ => {}
                }
            }

            // Règle 2 : crates portables wasm, sans dépendance native non conditionnée.
            if is_portable(me)
                && dep.unconditioned
                && PORTABLE_FORBIDDEN.contains(&dep.name.as_str())
            {
                out.push(Violation {
                    krate: node.name.clone(),
                    dep: Some(dep.name.clone()),
                    rule: R2,
                    detail: "dépendance native interdite dans un crate portable wasm".into(),
                });
            }

            // Règle 3 : personne ne dépend d'un point d'entrée.
            if dep.internal && short(&dep.name).is_some_and(|s| ENTRY_POINTS.contains(&s)) {
                out.push(Violation {
                    krate: node.name.clone(),
                    dep: Some(dep.name.clone()),
                    rule: R3,
                    detail: "dépend d'un point d'entrée".into(),
                });
            }

            // Règle 4 : `app` ne tire pas directement les dépendances natives du transport.
            if me == "app" && dep.unconditioned && APP_FORBIDDEN.contains(&dep.name.as_str()) {
                out.push(Violation {
                    krate: node.name.clone(),
                    dep: Some(dep.name.clone()),
                    rule: R4,
                    detail: "dépendance directe interdite dans `app`".into(),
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
    fn detecte_chaque_regle() {
        let nodes = vec![
            // Règle 1 : L2 dépend de L4.
            Node {
                name: "mixtape-audio".into(),
                deps: vec![dep("mixtape-ui", true, true)],
            },
            // Règle 2 : crate portable avec une dépendance native non conditionnée.
            Node {
                name: "mixtape-ui".into(),
                deps: vec![dep("tokio", false, true)],
            },
            // Règle 3 : dépendance vers un point d'entrée.
            Node {
                name: "mixtape-core".into(),
                deps: vec![dep("mixtape-installer", true, false)],
            },
            // Règle 4 : `app` tire directement iroh.
            Node {
                name: "mixtape-app".into(),
                deps: vec![dep("iroh", false, true)],
            },
            // Non classé.
            Node { name: "mixtape-nouveau".into(), deps: vec![] },
        ];
        let violations = check(&nodes);
        let regles: Vec<&str> = violations.iter().map(|v| v.rule).collect();
        assert!(regles.contains(&R1));
        assert!(regles.contains(&R2));
        assert!(regles.contains(&R3));
        assert!(regles.contains(&R4));
        assert_eq!(violations.len(), 6, "1 dépendance montante, 1 non classé, 4 règles");
    }

    #[test]
    fn ignore_les_dependances_conditionnees_et_les_vrais_liens() {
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
