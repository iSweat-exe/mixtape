//! The YouTube Music account. The sign-in itself happens in a web view the front end opens;
//! what it brings back are the session cookies, kept in the system keystore.

use mixtape_provider_ytmusic::Cookies;
use mixtape_userdata::settings;

/// Where the web view starts, and the site it is back on once signed in.
pub use mixtape_provider_ytmusic::{
    MUSIC_URL as YOUTUBE_MUSIC_URL, SIGN_IN_URL as YOUTUBE_SIGN_IN_URL,
};

/// Whether this `Cookie` header is the one of a signed-in account.
pub fn is_youtube_session(header: &str) -> bool {
    Cookies::session(header).is_some()
}

/// Keeps the session found in a `Cookie` header.
pub fn save_youtube_session(header: &str) -> Result<(), String> {
    let session = Cookies::session(header).ok_or("not the cookies of a signed-in account")?;
    settings::store_chunked(settings::YTMUSIC_COOKIES, Some(&session.0))
}
