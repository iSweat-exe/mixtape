//! Deux appareils réels (deux nœuds iroh sur la boucle locale, sans relais ni
//! annuaire) éditent la même playlist, hors ligne puis en ligne, et convergent.

use std::time::Duration;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_sync::store::Store;
use mixtape_sync::{Error, Identity, LinkKind, NetworkConfig, Node, PlaylistId, Role};

fn track(id: &str) -> TrackRef {
    let mut t = TrackRef::new(ProviderId::Spotify, id);
    t.title = Some(format!("Titre {id}"));
    t.artist = Some("Artiste".into());
    t
}

async fn node(pseudo: &str, store: Option<Store>, identity: Option<Identity>) -> Node {
    Node::spawn(
        identity.unwrap_or_else(Identity::generate),
        Some(pseudo.into()),
        NetworkConfig::local_only(),
        store,
    )
    .await
    .expect("démarrage du nœud")
}

/// Attend qu'une condition devienne vraie (la diffusion est asynchrone).
async fn eventually(what: &str, mut f: impl FnMut() -> bool) {
    for _ in 0..200 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("délai dépassé : {what}");
}

fn ids(n: &Node, id: &PlaylistId) -> Vec<String> {
    n.playlist(id)
        .map(|v| v.tracks.into_iter().map(|t| t.track.id).collect())
        .unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_devices_edit_offline_then_converge_online() {
    let ines = node("Inès", None, None).await;
    let bob = node("Bob", None, None).await;

    let id = ines.create_playlist("Route du soir").unwrap();
    for t in ["a", "b", "c"] {
        ines.push_track(&id, &track(t)).unwrap();
    }
    let link = ines
        .invite(&id, Role::Editor, Duration::from_secs(3600), false)
        .unwrap();
    assert_eq!(bob.join(&link).await.unwrap(), id);
    eventually("Bob reçoit la playlist", || {
        ids(&bob, &id) == ["a", "b", "c"]
    })
    .await;

    // En ligne : une édition se propage en direct.
    bob.push_track(&id, &track("live")).unwrap();
    eventually("Inès voit l'ajout de Bob", || {
        ids(&ines, &id).contains(&"live".into())
    })
    .await;
    let diag = ines.diagnostics();
    assert!(
        diag.peers.iter().any(|p| p.link == LinkKind::Direct),
        "{diag:#?}"
    );

    // Hors ligne : chacun édite de son côté.
    ines.set_online(false).await;
    bob.set_online(false).await;
    ines.push_track(&id, &track("d")).unwrap();
    ines.move_track(&id, 0, 2).unwrap();
    bob.remove_track(&id, 1).unwrap();
    bob.push_track(&id, &track("e")).unwrap();
    bob.set_title(&id, "Route du soir (v2)").unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_ne!(
        ines.deep_value(&id),
        bob.deep_value(&id),
        "rien ne passe hors ligne"
    );

    // De retour en ligne : rattrapage par vecteurs de version, convergence.
    ines.set_online(true).await;
    bob.set_online(true).await;
    eventually("convergence", || {
        ines.deep_value(&id) == bob.deep_value(&id)
    })
    .await;
    let merged = ids(&ines, &id);
    for expected in ["d", "e", "live"] {
        assert!(
            merged.contains(&expected.to_string()),
            "{expected} manquant : {merged:?}"
        );
    }
    assert!(!merged.contains(&"b".to_string()));
    assert_eq!(ines.playlist(&id).unwrap().title, "Route du soir (v2)");
    let members = ines.playlist(&id).unwrap().members;
    assert_eq!(members.len(), 2);
    assert_eq!(members[1].pseudo.as_deref(), Some("Bob"));

    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn friends_keep_syncing_when_the_owner_is_away() {
    let ines = node("Inès", None, None).await;
    let bob = node("Bob", None, None).await;
    let carol = node("Carol", None, None).await;
    let id = ines.create_playlist("Samedi").unwrap();
    ines.push_track(&id, &track("a")).unwrap();
    let link_bob = ines
        .invite(&id, Role::Editor, Duration::from_secs(3600), false)
        .unwrap();
    bob.join(&link_bob).await.unwrap();
    eventually("Bob synchronisé", || ids(&bob, &id) == ["a"]).await;
    let link_carol = ines
        .invite(&id, Role::Editor, Duration::from_secs(3600), false)
        .unwrap();
    carol.join(&link_carol).await.unwrap();
    eventually("Carol synchronisée", || ids(&carol, &id) == ["a"]).await;

    // Inès part. Bob et Carol ne se sont jamais parlé, et il n'y a pas
    // d'annuaire : ils se joignent grâce aux adresses relayées par Inès.
    ines.set_online(false).await;
    bob.push_track(&id, &track("b")).unwrap();
    carol.push_track(&id, &track("c")).unwrap();
    tokio::join!(bob.sync_now(), carol.sync_now());
    eventually("Bob et Carol convergent sans Inès", || {
        bob.deep_value(&id) == carol.deep_value(&id) && ids(&bob, &id).len() == 3
    })
    .await;

    // Au retour d'Inès, elle rattrape tout.
    ines.set_online(true).await;
    eventually("Inès rattrape", || {
        ines.deep_value(&id) == bob.deep_value(&id)
    })
    .await;
    ines.shutdown().await;
    bob.shutdown().await;
    carol.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn expired_or_forged_invites_are_refused() {
    let ines = node("Inès", None, None).await;
    let bob = node("Bob", None, None).await;
    let id = ines.create_playlist("Privée").unwrap();
    let expired = ines
        .invite(&id, Role::Editor, Duration::ZERO, false)
        .unwrap();
    assert!(matches!(
        bob.join(&expired).await,
        Err(Error::InviteExpired)
    ));
    assert!(bob.join("mixtape://join/nimporte-quoi").await.is_err());
    assert!(bob.playlists().is_empty());

    // Un lecteur rejoint, mais ne peut rien modifier.
    let reader = ines
        .invite(&id, Role::Reader, Duration::from_secs(60), false)
        .unwrap();
    bob.join(&reader).await.unwrap();
    assert!(matches!(
        bob.push_track(&id, &track("x")),
        Err(Error::Forbidden(_))
    ));
    ines.shutdown().await;
    bob.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn local_copy_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let identity = Identity::generate();
    let n = node(
        "Inès",
        Some(Store::open(dir.path()).unwrap()),
        Some(identity.clone()),
    )
    .await;
    let id = n.create_playlist("Gardée").unwrap();
    n.push_track(&id, &track("a")).unwrap();
    n.shutdown().await;

    let n2 = node(
        "Inès",
        Some(Store::open(dir.path()).unwrap()),
        Some(identity),
    )
    .await;
    assert_eq!(ids(&n2, &id), ["a"]);
    assert_eq!(n2.playlist(&id).unwrap().my_role, Some(Role::Owner));
    n2.push_track(&id, &track("b")).unwrap();
    assert_eq!(ids(&n2, &id), ["a", "b"]);
    n2.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn friends_playlists_are_offered_and_links_can_be_revoked() {
    let ines = node("Inès", None, None).await;
    let bob = node("Bob", None, None).await;
    let shared = ines.create_playlist("Commune").unwrap();
    let link = ines
        .invite(&shared, Role::Editor, Duration::from_secs(3600), false)
        .unwrap();
    bob.join(&link).await.unwrap();
    // Une seconde playlist, visible des amis : Bob se la voit proposer.
    let friends = ines.create_playlist("Pour les amis").unwrap();
    let mut settings = ines.playlist(&friends).unwrap().settings;
    settings.visibility = mixtape_sync::Visibility::Friends;
    ines.set_settings(&friends, &settings).unwrap();
    ines.offer(&friends, bob.identity().user(), Role::Editor)
        .unwrap();
    eventually("Bob reçoit l'offre", || {
        bob.offers().iter().any(|o| o.playlist == friends)
    })
    .await;
    let offer = bob
        .offers()
        .into_iter()
        .find(|o| o.playlist == friends)
        .unwrap();
    assert_eq!(bob.join(&offer.to_link()).await.unwrap(), friends);

    // Révocation : le lien émis avant ne fait plus entrer personne ; Bob reste.
    assert!(ines.active_links(&shared) >= 1);
    ines.revoke_links(&shared).unwrap();
    assert_eq!(ines.active_links(&shared), 0);
    let carol = node("Carol", None, None).await;
    assert!(carol.join(&link).await.is_err(), "lien révoqué");
    assert!(
        ines.playlist(&shared)
            .unwrap()
            .members
            .iter()
            .any(|m| m.user == bob.identity().user())
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failed_rejoin_keeps_the_local_copy_and_long_histories_arrive() {
    let ines = node("Inès", None, None).await;
    let bob = node("Bob", None, None).await;
    let id = ines.create_playlist("Longue").unwrap();
    // Plus de mises à jour qu'une trame n'en porte : l'envoi est découpé.
    for i in 0..600 {
        ines.push_track(&id, &track(&format!("t{i}"))).unwrap();
    }
    let link = ines
        .invite(&id, Role::Editor, Duration::from_secs(3600), false)
        .unwrap();
    bob.join(&link).await.unwrap();
    eventually("Bob reçoit les 600 pistes", || ids(&bob, &id).len() == 600).await;

    // L'hôte injoignable : rejoindre échoue, la copie de Bob reste.
    ines.set_online(false).await;
    bob.set_online(false).await;
    bob.set_online(true).await;
    assert!(bob.join(&link).await.is_err());
    assert_eq!(
        ids(&bob, &id).len(),
        600,
        "la copie locale n'est pas effacée"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_network_journal_is_bounded() {
    let n = node("Seul", None, None).await;
    for i in 0..260 {
        n.set_online(i % 2 == 0).await;
    }
    let journal = n.journal();
    assert!(!journal.is_empty());
    assert!(journal.len() <= 200, "{}", journal.len());
}
