//! The photos friends send, kept on this device. One test: the folder is set once per process.

#![allow(clippy::unwrap_used, reason = "a test stops at the first surprise")]

use std::io::Cursor;

use mixtape_share::Identity;
use mixtape_userdata::avatars;

fn picture(
    side: u32,
    shade: u8,
) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(side, side, image::Rgb([shade; 3])))
        .write_to(&mut out, image::ImageFormat::Png)
        .unwrap();
    out.into_inner()
}

#[test]
fn a_photo_is_kept_replaced_and_removed() {
    let dir = tempfile::tempdir().unwrap();
    mixtape_core::layout::set_base_dir(dir.path().to_owned());
    let lea = Identity::generate().user();
    let shown = || {
        let known = avatars::known();
        known.into_iter().find(|(user, _)| *user == lea).map(|(_, path)| path)
    };
    assert_eq!(shown(), None);

    avatars::update_friend(&lea, Some(&picture(8, 10)));
    let first = shown().unwrap();
    assert_eq!(std::fs::read(&first).unwrap(), picture(8, 10));

    // Another photo has another path, for the interface to load it.
    avatars::update_friend(&lea, Some(&picture(8, 200)));
    let second = shown().unwrap();
    assert_ne!(first, second);
    assert!(!first.exists());

    // What is not a picture, or too large a one, changes nothing.
    avatars::update_friend(&lea, Some(b"<svg/>"));
    avatars::update_friend(&lea, Some(&picture(1025, 0)));
    assert_eq!(shown(), Some(second.clone()));

    avatars::update_friend(&lea, None);
    assert_eq!(shown(), None);
    assert!(!second.exists());
}
