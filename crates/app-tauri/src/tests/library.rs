//! Profiles, likes, history, settings and backups.

use serde_json::{Value, json};

use super::{bench, call, isolate, text, track, window};

#[test]
fn nothing_answers_before_a_profile_is_chosen() {
    // The folders of the tests, not those of the person running them.
    isolate();
    let window = window();
    for command in [
        "snapshot",
        "likes",
        "settings",
        "playlists",
        "skip_next",
        "import_state",
        "lastfm_status",
        "pairing_state",
        "listen_leave",
        "spotify_status",
        "backup_now",
    ] {
        let refused = call(&window, command, json!({}));
        assert_eq!(refused, Err(json!("no profile chosen yet")), "{command}");
    }
    let unknown = call(&window, "open_profile", json!({ "id": "../elsewhere" }));
    assert_eq!(unknown, Err(json!("unknown profile")));
}

#[test]
fn a_like_is_kept_until_it_is_taken_back() {
    let bench = bench();
    assert_eq!(bench.ok("toggle_like", json!({ "track": track("liked") })), true);
    assert_eq!(bench.ok("likes", json!({}))[0]["id"], "liked");
    assert_eq!(bench.ok("toggle_like", json!({ "track": track("liked") })), false);
    assert_eq!(bench.ok("likes", json!({})), json!([]));
}

#[test]
fn a_podcast_is_followed_then_left() {
    let bench = bench();
    let show = json!({ "id": "MPSPshow", "title": "Show", "author": "Host", "image": null });
    assert_eq!(bench.ok("toggle_podcast", json!({ "show": show })), true);
    assert_eq!(bench.ok("podcasts", json!({}))[0]["title"], "Show");
    assert_eq!(bench.ok("toggle_podcast", json!({ "show": show })), false);
    assert_eq!(bench.ok("episodes", json!({})), json!([]));
}

#[test]
fn an_empty_history_is_a_page_too() {
    let bench = bench();
    bench.ok("clear_history", json!({}));
    let page = bench.ok("history", json!({ "period": "week" }));
    assert!(page.is_object());
}

#[test]
fn settings_are_saved_and_read_again() {
    let bench = bench();
    let mut settings = bench.ok("settings", json!({}))["settings"].clone();
    settings["audio"]["output"] = json!("No such device");
    settings["network"]["offline"] = json!(false);
    bench.ok("set_settings", json!({ "settings": settings }));
    assert_eq!(bench.ok("settings", json!({}))["settings"], settings);

    settings["audio"]["output"] = Value::Null;
    settings["network"]["offline"] = json!(true);
    bench.ok("set_settings", json!({ "settings": settings }));
    assert_eq!(mixtape_userdata::settings::Settings::load().audio.output, None);
}

#[test]
fn a_profile_is_backed_up_and_comes_back_as_another_one() {
    let bench = bench();
    bench.ok("rename_profile", json!({ "name": "Zoe" }));
    let file = bench.folder.join("copy");
    bench.ok("export_profile", json!({ "path": text(&file) }));
    let written = file.with_extension(mixtape_userdata::backup::EXTENSION);
    assert!(written.is_file(), "the extension is added");

    let count = |profiles: &Value| profiles.as_array().unwrap().len();
    let imported = bench.ok("import_profile", json!({ "path": text(&written) }));
    assert_eq!(count(&imported), 2);
    let added = bench.ok("add_profile", json!({ "name": "Lea" }));
    assert_eq!(count(&added), 3);
    bench.refused("add_profile", json!({ "name": "  " }));
    assert_eq!(
        bench.refused("remove_profile", json!({ "id": "default" })),
        "this profile is in use"
    );
    // An open application stays on its profile: the choice is for the next start.
    bench.ok("open_profile", json!({ "id": added[2]["id"] }));
    assert_eq!(bench.ok("boot", json!({}))["active"], "default");
    for profile in added.as_array().unwrap().iter().skip(1) {
        bench.ok("remove_profile", json!({ "id": profile["id"] }));
    }
    assert_eq!(count(&bench.ok("boot", json!({}))["profiles"]), 1);

    let broken = bench.file("broken.mixtape", b"not a backup");
    bench.refused("import_profile", json!({ "path": text(&broken) }));
}

#[test]
fn a_backup_goes_to_the_chosen_folder() {
    let bench = bench();
    assert_eq!(bench.refused("backup_now", json!({})), "no folder chosen");
    let cloud = bench.folder.join("cloud");
    std::fs::create_dir_all(&cloud).unwrap();
    let running = bench.running();
    running.desk.update_settings(|s| s.backup.folder = Some(cloud.clone())).unwrap();
    let written = bench.ok("backup_now", json!({}));
    assert!(std::path::Path::new(written.as_str().unwrap()).starts_with(&cloud));
    running.desk.update_settings(|s| s.backup.folder = None).unwrap();
    bench.ok("cloud_folders", json!({}));
}

#[test]
fn a_photo_is_cropped_shown_and_removed() {
    let bench = bench();
    assert_eq!(bench.ok("photo", json!({})), Value::Null);
    let picture = concat!(env!("CARGO_MANIFEST_DIR"), "/icons/128x128.png");
    let shown = bench.ok("set_photo", json!({ "path": picture }));
    assert!(std::path::Path::new(shown.as_str().unwrap()).is_file());
    assert_eq!(bench.ok("photo", json!({})), shown);
    assert!(bench.ok("member_photos", json!({})).is_object());
    bench.ok("remove_photo", json!({}));
    assert_eq!(bench.ok("photo", json!({})), Value::Null);
    let text_file = bench.file("photo.png", b"not a picture");
    bench.refused("set_photo", json!({ "path": text(&text_file) }));
}

#[test]
fn only_a_picture_or_a_video_is_shown_behind_the_interface() {
    let bench = bench();
    let running = bench.running();
    let picture = bench.file("wall.png", b"");
    let secret = bench.file("secret.txt", b"");
    let show = |image: &std::path::Path, video: bool| {
        running
            .desk
            .update_settings(|s| {
                s.appearance.image_path = Some(image.to_owned());
                s.appearance.video_path = Some(image.to_owned());
            })
            .unwrap();
        bench.ok("background_file", json!({ "video": video }))
    };
    assert_eq!(show(&picture, false), json!(text(&picture)));
    assert_eq!(show(&picture, true), Value::Null, "a picture is not a video");
    assert_eq!(show(&secret, false), Value::Null);
    assert_eq!(show(&bench.folder.join("gone.png"), false), Value::Null);
}

#[test]
fn the_about_page_names_this_version() {
    let bench = bench();
    let about = bench.ok("about", json!({}));
    assert_eq!(about["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(about["folders"].as_array().unwrap().len(), 4);
    assert!(!bench.ok("equalizer_presets", json!({})).as_array().unwrap().is_empty());
    assert!(bench.ok("outputs", json!({})).is_array());
    assert!(bench.ok("playback_tools", json!({})).is_object());
}
