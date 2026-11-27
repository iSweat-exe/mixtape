//! Diagnostic avec la session Google enregistrée par l'app (coffre du système).
//! N'affiche jamais la valeur des cookies.
//! `cargo test -p mixtape-ytmusic --test session -- --ignored --nocapture`

use mixtape_ytmusic::{Cookies, YtMusic};

fn stored() -> Option<Cookies> {
    let mut text = String::new();
    for i in 0..8 {
        match keyring::Entry::new("mixtape", &format!("ytmusic-cookies-{i}"))
            .ok()?
            .get_password()
        {
            Ok(p) => text.push_str(&p),
            Err(_) => break,
        }
    }
    (!text.is_empty()).then_some(Cookies(text))
}

#[test]
#[ignore]
fn library_with_stored_session() {
    let Some(c) = stored() else {
        panic!("aucune session enregistrée")
    };
    let names: Vec<&str> =
        c.0.split(';')
            .filter_map(|kv| kv.trim().split_once('=').map(|x| x.0))
            .collect();
    println!("cookies ({} car.) : {names:?}", c.0.len());
    println!("valide : {}", c.is_valid());
    let yt = YtMusic::new(Some(c));
    match yt.library() {
        Ok(l) => println!(
            "bibliothèque : {} titres aimés, {} playlists",
            l.liked.len(),
            l.playlists.len()
        ),
        Err(e) => panic!("bibliothèque : {e:?}"),
    }
    for id in ["FEmusic_liked_videos", "FEmusic_liked_playlists"] {
        match yt.debug_browse(id) {
            Ok(v) => {
                let logged = v
                    .pointer("/responseContext/serviceTrackingParams")
                    .and_then(|p| p.as_array())
                    .map(|a| {
                        a.iter()
                            .flat_map(|s| s["params"].as_array().cloned().unwrap_or_default())
                            .filter(|p| p["key"].as_str().is_some_and(|k| k.contains("logged_in")))
                            .map(|p| format!("{}={}", p["key"], p["value"]))
                            .collect::<Vec<_>>()
                    });
                let top: Vec<&String> = v
                    .as_object()
                    .map(|o| o.keys().collect())
                    .unwrap_or_default();
                let s = v.to_string();
                let count = |k: &str| s.matches(k).count();
                println!(
                    "{id}: clés {top:?} ; connecté {logged:?} ; listItems {} ; twoRow {} ; alerts {}",
                    count("musicResponsiveListItemRenderer"),
                    count("musicTwoRowItemRenderer"),
                    count("alertRenderer")
                );
                let mut keys = std::collections::BTreeMap::<String, usize>::new();
                fn walk(
                    v: &serde_json::Value,
                    keys: &mut std::collections::BTreeMap<String, usize>,
                ) {
                    match v {
                        serde_json::Value::Object(m) => {
                            for (k, c) in m {
                                if k.ends_with("Renderer")
                                    || k.ends_with("Model")
                                    || k.contains("ontinuation")
                                {
                                    *keys.entry(k.clone()).or_default() += 1;
                                }
                                walk(c, keys);
                            }
                        }
                        serde_json::Value::Array(a) => a.iter().for_each(|c| walk(c, keys)),
                        _ => {}
                    }
                }
                walk(&v, &mut keys);
                println!("  renderers : {keys:?}");
                let mut msgs = Vec::new();
                mixtape_ytmusic::parse::collect(&v, "messageRenderer", &mut msgs);
                mixtape_ytmusic::parse::collect(&v, "musicTwoRowItemRenderer", &mut msgs);
                for m in msgs {
                    println!(
                        "  texte : {:?} / {:?}",
                        m.get("text")
                            .or(m.get("title"))
                            .and_then(mixtape_ytmusic::parse::text),
                        m.get("subtext").map(|x| x
                            .to_string()
                            .chars()
                            .take(120)
                            .collect::<String>())
                    );
                }
                let mut pts = Vec::new();
                for m in s.match_indices("\"pageType\":\"") {
                    pts.push(s[m.0 + 12..].split('"').next().unwrap_or("").to_owned());
                }
                println!("  pageTypes : {pts:?}");
                if let Some(e) = v.get("error") {
                    println!("  erreur : {e}");
                }
            }
            Err(e) => println!("{id}: erreur {e:?}"),
        }
    }
}
