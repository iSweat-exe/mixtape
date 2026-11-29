//! Écoute synchronisée à trois appareils réels (nœuds iroh sur la boucle
//! locale), chacun avec son propre compte : l'hôte pilote, les invités suivent.

use std::time::Duration;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_sync::{
    Command, Event, GuestRights, Identity, ListenStatus, NetworkConfig, Node, PlaybackState, Role,
    Track,
};

fn track(id: &str) -> TrackRef {
    let mut t = TrackRef::new(ProviderId::YtMusic, id);
    t.title = Some(format!("Titre {id}"));
    t.artist = Some("Artiste".into());
    t.duration_ms = Some(200_000);
    t
}

async fn node(pseudo: &str) -> Node {
    Node::spawn(
        Identity::generate(),
        Some(pseudo.into()),
        NetworkConfig::local_only(),
        None,
    )
    .await
    .expect("démarrage du nœud")
}

async fn eventually(what: &str, mut f: impl FnMut() -> bool) {
    for _ in 0..300 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("délai dépassé : {what}");
}

use mixtape_core::now_ms;

fn playing(id: &str, position_ms: u64) -> PlaybackState {
    PlaybackState {
        track: Track(track(id)),
        playing: true,
        position_ms,
        at_ms: now_ms(),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn three_devices_follow_the_same_playback() {
    let sacha = node("Sacha").await;
    let ines = node("Inès").await;
    let marc = node("Marc").await;

    // Inès est déjà amie (playlist partagée) : elle reçoit une invitation directe.
    let pl = sacha.create_playlist("Route du dimanche").unwrap();
    let link = sacha
        .invite(&pl, Role::Editor, Duration::from_secs(3600), false)
        .unwrap();
    ines.join(&link).await.unwrap();
    eventually("Sacha voit Inès connectée", || {
        sacha.friends().iter().any(|f| f.online())
    })
    .await;

    let mut ines_events = ines.subscribe();
    let session = sacha
        .start_listening("Route du dimanche", Some(pl), GuestRights::HOST_ONLY)
        .await
        .unwrap();
    sacha.publish_playback(Some(playing("a", 30_000)), vec![track("b"), track("c")]);

    sacha
        .invite_to_listen(ines.identity().user())
        .expect("Inès est connectée");
    let invite = loop {
        match tokio::time::timeout(Duration::from_secs(10), ines_events.recv())
            .await
            .expect("invitation reçue")
            .unwrap()
        {
            Event::ListenInvited(i) => break i,
            _ => continue,
        }
    };
    assert_eq!(invite.session, session);
    assert_eq!(ines.listen_invites().len(), 1);
    ines.join_listening(invite).await.unwrap();

    // Marc n'est l'ami de personne : il entre par un lien.
    let listen_link = sacha.listen_link(Duration::from_secs(600)).unwrap();
    marc.join_listening_link(&listen_link).await.unwrap();

    // Tous les trois voient la même piste et les trois participants.
    for (name, n) in [("Sacha", &sacha), ("Inès", &ines), ("Marc", &marc)] {
        eventually(
            &format!("{name} voit trois participants et la piste a"),
            || {
                n.listening().is_some_and(|v| {
                    v.participants.len() == 3 && v.now.as_ref().is_some_and(|s| s.track.0.id == "a")
                })
            },
        )
        .await;
    }
    // Horloge mesurée et position attendue cohérente (même machine : écart faible).
    eventually("Marc a mesuré l'horloge de l'hôte", || {
        marc.listening().is_some_and(|v| {
            v.clock_offset_ms.is_some_and(|o| o.abs() < 200) && v.expected_position_ms().is_some()
        })
    })
    .await;
    let host_pos = sacha.listening().unwrap().expected_position_ms().unwrap();
    let marc_pos = marc.listening().unwrap().expected_position_ms().unwrap();
    assert!(
        host_pos.abs_diff(marc_pos) < 500,
        "{host_pos} vs {marc_pos}"
    );

    // L'hôte passe à la piste suivante : les invités suivent.
    sacha.publish_playback(Some(playing("b", 0)), vec![track("c")]);
    for n in [&ines, &marc] {
        eventually("piste b chez les invités", || {
            n.listening()
                .is_some_and(|v| v.now.as_ref().is_some_and(|s| s.track.0.id == "b"))
        })
        .await;
    }

    // Statut d'un invité visible chez les autres.
    marc.report_listen_status(ListenStatus::Buffering, None, Some("ytmusic".into()), true);
    eventually("Inès voit Marc en mémoire tampon", || {
        ines.listening().is_some_and(|v| {
            v.participants
                .iter()
                .any(|p| p.status == ListenStatus::Buffering && p.substitute)
        })
    })
    .await;

    // Droits : « hôte seulement » interdit la pause, autorise le vote.
    assert!(marc.listen_command(Command::Pause).is_err());
    marc.listen_command(Command::Vote("ytmusic:c".into()))
        .unwrap();
    eventually("le vote de Marc est compté partout", || {
        ines.listening()
            .is_some_and(|v| v.upcoming.first().is_some_and(|u| u.votes == 1))
    })
    .await;

    // L'hôte ouvre le contrôle à tous : la pause d'Inès lui parvient.
    let mut host_events = sacha.subscribe();
    sacha.set_listen_rights(GuestRights::ALL);
    eventually("Inès reçoit les nouveaux droits", || {
        ines.listening().is_some_and(|v| v.my_rights.pause)
    })
    .await;
    ines.listen_command(Command::Pause).unwrap();
    let from = loop {
        match tokio::time::timeout(Duration::from_secs(10), host_events.recv())
            .await
            .expect("commande reçue")
            .unwrap()
        {
            Event::ListenCommand {
                from,
                cmd: Command::Pause,
                ..
            } => break from,
            _ => continue,
        }
    };
    assert_eq!(from, ines.identity().user());

    // Saut dans la piste et choix d'un titre : ils parviennent aussi à l'hôte.
    ines.listen_command(Command::Seek(42_000)).unwrap();
    ines.listen_command(Command::Play(Track(track("d"))))
        .unwrap();
    let (mut seek, mut play) = (false, false);
    while !(seek && play) {
        match tokio::time::timeout(Duration::from_secs(10), host_events.recv())
            .await
            .expect("commandes reçues")
            .unwrap()
        {
            Event::ListenCommand {
                cmd: Command::Seek(42_000),
                ..
            } => seek = true,
            Event::ListenCommand {
                cmd: Command::Play(t),
                ..
            } if t.0.id == "d" => play = true,
            _ => continue,
        }
    }

    // L'hôte termine : la session se ferme chez tout le monde.
    sacha.leave_listening();
    for n in [&ines, &marc] {
        eventually("session fermée chez l'invité", || n.listening().is_none()).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_uninvited_peer_is_ignored() {
    let host = node("Hôte").await;
    let guest = node("Invité").await;
    let session = host
        .start_listening("Soirée", None, GuestRights::ALL)
        .await
        .unwrap();
    let link = host.listen_link(Duration::from_secs(60)).unwrap();
    let mut invite = mixtape_sync::ListenInvite::parse(&link).unwrap();
    // Capacité trafiquée (droits gonflés) : refusée avant même de se connecter.
    invite.capability.capability.guest = Some(guest.identity().user());
    assert!(guest.join_listening(invite).await.is_err());
    assert_eq!(host.listening().unwrap().id, session);
    assert_eq!(host.listening().unwrap().participants.len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_host_hands_over_to_a_guest() {
    let sacha = node("Sacha").await;
    let ines = node("Inès").await;
    let marc = node("Marc").await;
    sacha
        .start_listening("Relais", None, GuestRights::HOST_ONLY)
        .await
        .unwrap();
    sacha.publish_playback(Some(playing("a", 10_000)), vec![track("b")]);
    let link = sacha.listen_link(Duration::from_secs(600)).unwrap();
    ines.join_listening_link(&link).await.unwrap();
    marc.join_listening_link(&link).await.unwrap();
    for n in [&sacha, &ines, &marc] {
        eventually("trois participants", || {
            n.listening().is_some_and(|v| v.participants.len() == 3)
        })
        .await;
    }

    // Un invité ne peut pas passer la main.
    assert!(ines.transfer_host(marc.identity().user()).is_err());

    // Sacha passe la main à Inès : tout le monde la reconnaît comme hôte.
    let ines_user = ines.identity().user();
    sacha.transfer_host(ines_user).unwrap();
    eventually("Inès est l'hôte chez elle", || {
        ines.listening()
            .is_some_and(|v| v.am_host && v.my_rights.skip)
    })
    .await;
    for n in [&sacha, &marc] {
        eventually("Inès est l'hôte chez les autres", || {
            n.listening()
                .is_some_and(|v| v.host == ines_user && !v.am_host)
        })
        .await;
    }
    // Sacha reste dans la session, avec les droits des invités.
    assert!(sacha.listening().unwrap().participants.len() == 3);
    assert!(sacha.listen_command(Command::Pause).is_err());

    // La nouvelle hôte pilote : sa piste parvient aux deux autres.
    ines.publish_playback(Some(playing("c", 0)), vec![]);
    for n in [&sacha, &marc] {
        eventually("piste c de la nouvelle hôte", || {
            n.listening()
                .is_some_and(|v| v.now.as_ref().is_some_and(|s| s.track.0.id == "c"))
        })
        .await;
    }
    // Les participants restent là (pas d'expiration de l'ancien hôte).
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(marc.listening().unwrap().participants.len(), 3);

    // Fin par la nouvelle hôte : fermée chez tout le monde.
    ines.leave_listening();
    for (name, n) in [("Sacha", &sacha), ("Marc", &marc)] {
        eventually(&format!("session fermée chez {name}"), || {
            n.listening().is_none()
        })
        .await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn profile_photos_reach_friends() {
    let sacha = node("Sacha").await;
    let ines = node("Inès").await;
    // Photo posée avant la connexion : envoyée dès qu'Inès se connecte.
    sacha.set_avatar(Some(vec![0xFF, 0xD8, 0xFF, 1, 2, 3]));
    let pl = sacha.create_playlist("Amis").unwrap();
    let link = sacha
        .invite(&pl, Role::Editor, Duration::from_secs(3600), false)
        .unwrap();
    ines.join(&link).await.unwrap();
    let sacha_user = sacha.identity().user();
    let photo_of_sacha = |want: Option<Vec<u8>>| {
        ines.friends()
            .iter()
            .any(|f| f.user == sacha_user && f.avatar == want)
    };
    eventually("Inès reçoit la photo de Sacha", || {
        photo_of_sacha(Some(vec![0xFF, 0xD8, 0xFF, 1, 2, 3]))
    })
    .await;

    // Changée puis retirée : suivie en direct.
    sacha.set_avatar(Some(vec![9, 9, 9]));
    eventually("nouvelle photo", || photo_of_sacha(Some(vec![9, 9, 9]))).await;
    sacha.set_avatar(None);
    eventually("photo retirée", || photo_of_sacha(None)).await;

    // Trop lourde : jamais envoyée.
    sacha.set_avatar(Some(vec![0; mixtape_sync::AVATAR_MAX_BYTES + 1]));
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(photo_of_sacha(None));
}
