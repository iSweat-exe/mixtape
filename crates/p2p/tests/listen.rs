//! Synchronized listening across three real devices (iroh nodes on the loopback), each with
//! its own account: the host drives, the guests follow.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::too_many_lines)]

use std::time::Duration;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_p2p::{
    Command, Event, GuestRights, Identity, ListenStatus, NetworkConfig, Node, PlaybackState, Role,
    Track,
};

fn track(id: &str) -> TrackRef {
    let mut t = TrackRef::new(ProviderId::YtMusic, id);
    t.title = Some(format!("Title {id}"));
    t.artist = Some("Artist".into());
    t.duration_ms = Some(200_000);
    t
}

async fn node(pseudo: &str) -> Node {
    Node::spawn(Identity::generate(), Some(pseudo.into()), NetworkConfig::local_only(), None)
        .await
        .expect("node startup")
}

async fn eventually(
    what: &str,
    mut f: impl FnMut() -> bool,
) {
    for _ in 0..300 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("timed out: {what}");
}

use mixtape_core::now_ms;

fn playing(
    id: &str,
    position_ms: u64,
) -> PlaybackState {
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
    let ines = node("Ines").await;
    let marc = node("Marc").await;

    // Ines is already a friend (shared playlist): she gets a direct invitation.
    let pl = sacha.create_playlist("Sunday drive").unwrap();
    let link = sacha.invite(&pl, Role::Editor, Duration::from_secs(3600), false).unwrap();
    ines.join(&link).await.unwrap();
    eventually("Sacha sees Ines connected", || sacha.friends().iter().any(|f| f.online())).await;

    let mut ines_events = ines.subscribe();
    let session = sacha
        .start_listening("Sunday drive", Some(pl), GuestRights::HOST_ONLY)
        .await
        .unwrap();
    sacha.publish_playback(Some(playing("a", 30_000)), vec![track("b"), track("c")]);

    sacha.invite_to_listen(ines.identity().user()).expect("Ines is connected");
    let invite = loop {
        match tokio::time::timeout(Duration::from_secs(10), ines_events.recv())
            .await
            .expect("invitation received")
            .unwrap()
        {
            Event::ListenInvited(i) => break i,
            _ => continue,
        }
    };
    assert_eq!(invite.session, session);
    assert_eq!(ines.listen_invites().len(), 1);
    ines.join_listening(invite).await.unwrap();

    // Marc is nobody's friend: he joins through a link.
    let listen_link = sacha.listen_link(Duration::from_secs(600)).unwrap();
    marc.join_listening_link(&listen_link).await.unwrap();

    // All three see the same track and the three participants.
    for (name, n) in [("Sacha", &sacha), ("Ines", &ines), ("Marc", &marc)] {
        eventually(&format!("{name} sees three participants and track a"), || {
            n.listening().is_some_and(|v| {
                v.participants.len() == 3 && v.now.as_ref().is_some_and(|s| s.track.0.id == "a")
            })
        })
        .await;
    }
    // Clock measured and expected position consistent (same machine: small offset).
    eventually("Marc measured the host's clock", || {
        marc.listening().is_some_and(|v| {
            v.clock_offset_ms.is_some_and(|o| o.abs() < 200) && v.expected_position_ms().is_some()
        })
    })
    .await;
    let host_pos = sacha.listening().unwrap().expected_position_ms().unwrap();
    let marc_pos = marc.listening().unwrap().expected_position_ms().unwrap();
    assert!(host_pos.abs_diff(marc_pos) < 500, "{host_pos} vs {marc_pos}");

    // The host moves to the next track: the guests follow.
    sacha.publish_playback(Some(playing("b", 0)), vec![track("c")]);
    for n in [&ines, &marc] {
        eventually("track b on the guests", || {
            n.listening()
                .is_some_and(|v| v.now.as_ref().is_some_and(|s| s.track.0.id == "b"))
        })
        .await;
    }

    // A guest's status is visible to the others.
    marc.report_listen_status(ListenStatus::Buffering, None, Some("ytmusic".into()), true);
    eventually("Ines sees Marc buffering", || {
        ines.listening().is_some_and(|v| {
            v.participants
                .iter()
                .any(|p| p.status == ListenStatus::Buffering && p.substitute)
        })
    })
    .await;

    // Rights: "host only" forbids pause, allows voting.
    assert!(marc.listen_command(Command::Pause).is_err());
    marc.listen_command(Command::Vote("ytmusic:c".into())).unwrap();
    eventually("Marc's vote is counted everywhere", || {
        ines.listening()
            .is_some_and(|v| v.upcoming.first().is_some_and(|u| u.votes == 1))
    })
    .await;

    // The host opens control to everyone: Ines's pause reaches them.
    let mut host_events = sacha.subscribe();
    sacha.set_listen_rights(GuestRights::ALL);
    eventually("Ines receives the new rights", || {
        ines.listening().is_some_and(|v| v.my_rights.pause)
    })
    .await;
    ines.listen_command(Command::Pause).unwrap();
    let from = loop {
        match tokio::time::timeout(Duration::from_secs(10), host_events.recv())
            .await
            .expect("command received")
            .unwrap()
        {
            Event::ListenCommand { from, cmd: Command::Pause, .. } => break from,
            _ => continue,
        }
    };
    assert_eq!(from, ines.identity().user());

    // Seek and track choice: they also reach the host.
    ines.listen_command(Command::Seek(42_000)).unwrap();
    ines.listen_command(Command::Play(Track(track("d")))).unwrap();
    let (mut seek, mut play) = (false, false);
    while !(seek && play) {
        match tokio::time::timeout(Duration::from_secs(10), host_events.recv())
            .await
            .expect("commands received")
            .unwrap()
        {
            Event::ListenCommand { cmd: Command::Seek(42_000), .. } => seek = true,
            Event::ListenCommand { cmd: Command::Play(t), .. } if t.0.id == "d" => play = true,
            _ => continue,
        }
    }

    // The host ends it: the session closes for everyone.
    sacha.leave_listening();
    for n in [&ines, &marc] {
        eventually("session closed on the guest", || n.listening().is_none()).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_uninvited_peer_is_ignored() {
    let host = node("Host").await;
    let guest = node("Guest").await;
    let session = host.start_listening("Evening", None, GuestRights::ALL).await.unwrap();
    let link = host.listen_link(Duration::from_secs(60)).unwrap();
    let mut invite = mixtape_p2p::ListenInvite::parse(&link).unwrap();
    // Tampered capability (inflated rights): refused before even connecting.
    invite.capability.capability.guest = Some(guest.identity().user());
    assert!(guest.join_listening(invite).await.is_err());
    assert_eq!(host.listening().unwrap().id, session);
    assert_eq!(host.listening().unwrap().participants.len(), 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_host_hands_over_to_a_guest() {
    let sacha = node("Sacha").await;
    let ines = node("Ines").await;
    let marc = node("Marc").await;
    sacha.start_listening("Relay", None, GuestRights::HOST_ONLY).await.unwrap();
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

    // A guest cannot hand over the host role.
    assert!(ines.transfer_host(marc.identity().user()).is_err());

    // Sacha hands over to Ines: everyone recognizes her as host.
    let ines_user = ines.identity().user();
    sacha.transfer_host(ines_user).unwrap();
    eventually("Ines is the host on her side", || {
        ines.listening().is_some_and(|v| v.am_host && v.my_rights.skip)
    })
    .await;
    for n in [&sacha, &marc] {
        eventually("Ines is the host on the others", || {
            n.listening().is_some_and(|v| v.host == ines_user && !v.am_host)
        })
        .await;
    }
    // Sacha stays in the session, with guest rights.
    assert!(sacha.listening().unwrap().participants.len() == 3);
    assert!(sacha.listen_command(Command::Pause).is_err());

    // The new host drives: her track reaches the two others.
    ines.publish_playback(Some(playing("c", 0)), vec![]);
    for n in [&sacha, &marc] {
        eventually("track c from the new host", || {
            n.listening()
                .is_some_and(|v| v.now.as_ref().is_some_and(|s| s.track.0.id == "c"))
        })
        .await;
    }
    // Participants stay (the old host does not expire).
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(marc.listening().unwrap().participants.len(), 3);

    // Ended by the new host: closed for everyone.
    ines.leave_listening();
    for (name, n) in [("Sacha", &sacha), ("Marc", &marc)] {
        eventually(&format!("session closed on {name}"), || n.listening().is_none()).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn profile_photos_reach_friends() {
    let sacha = node("Sacha").await;
    let ines = node("Ines").await;
    // Picture set before connecting: sent as soon as Ines connects.
    sacha.set_avatar(Some(vec![0xFF, 0xD8, 0xFF, 1, 2, 3]));
    let pl = sacha.create_playlist("Friends").unwrap();
    let link = sacha.invite(&pl, Role::Editor, Duration::from_secs(3600), false).unwrap();
    ines.join(&link).await.unwrap();
    let sacha_user = sacha.identity().user();
    let photo_of_sacha = |want: Option<Vec<u8>>| {
        ines.friends().iter().any(|f| f.user == sacha_user && f.avatar == want)
    };
    eventually("Ines receives Sacha's picture", || {
        photo_of_sacha(Some(vec![0xFF, 0xD8, 0xFF, 1, 2, 3]))
    })
    .await;

    // Changed then removed: followed live.
    sacha.set_avatar(Some(vec![9, 9, 9]));
    eventually("new picture", || photo_of_sacha(Some(vec![9, 9, 9]))).await;
    sacha.set_avatar(None);
    eventually("picture removed", || photo_of_sacha(None)).await;

    // Too heavy: never sent.
    sacha.set_avatar(Some(vec![0; mixtape_p2p::AVATAR_MAX_BYTES + 1]));
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(photo_of_sacha(None));
}
