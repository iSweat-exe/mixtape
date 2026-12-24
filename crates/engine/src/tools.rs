//! The programs that play what YouTube does not hand out directly: `yt-dlp`, and the
//! JavaScript runtime it needs. They are installed only when the user asks.

use mixtape_provider_ytmusic::ytdlp::{self, Progress};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackTools {
    pub yt_dlp: Option<String>,
    pub runtime: Option<String>,
    pub can_install: bool,
}

/// Blocking: the programs are run to learn their versions.
pub fn playback_tools() -> PlaybackTools {
    let found = ytdlp::tools();
    PlaybackTools {
        yt_dlp: found.yt_dlp,
        runtime: found.runtime,
        can_install: ytdlp::can_install(),
    }
}

/// Downloads the latest `yt-dlp`, and Deno unless the user's own runtime does. Blocking.
pub fn install_playback_tools() -> Result<PlaybackTools, String> {
    let progress = Progress::default();
    ytdlp::install(&progress)?;
    let ours = ytdlp::runtime_path().is_some_and(|p| p.is_file());
    // The copy installed earlier is brought up to date; someone else's is left alone.
    if ours || !ytdlp::has_js_runtime() {
        ytdlp::install_runtime(&progress)?;
    }
    Ok(playback_tools())
}
