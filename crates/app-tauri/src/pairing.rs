//! Pairing a phone: the computer shows a code (Settings › Profile › Add a device), the phone
//! reads it and receives the profile.

use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use mixtape_engine::{Offer, OfferStatus, apply_pairing, pairing_bundle, receive_pairing};
use qrcode::QrCode;
use qrcode::render::svg;
use serde::Serialize;
use tauri::{Emitter, State};

use crate::AppHandle;
use crate::core::Core;
use crate::data::blocking;

/// Event carrying, on the phone, the code to compare with the computer's.
const CODE_EVENT: &str = "pairing-code";

/// The offer the computer is showing, if any.
pub type Slot = Arc<Mutex<Option<Offer>>>;

fn lock(slot: &Slot) -> MutexGuard<'_, Option<Offer>> {
    slot.lock().unwrap_or_else(|e| e.into_inner())
}

/// Closing an offer waits for the network: not on the calling thread.
fn discard(offer: Option<Offer>) {
    if let Some(offer) = offer {
        thread::spawn(move || drop(offer));
    }
}

#[derive(Serialize)]
pub struct PairingCode {
    /// What the QR code holds, to type or paste where there is no camera.
    link: String,
    /// The QR code, as an SVG picture.
    image: String,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum PairingState {
    Closed,
    Waiting,
    Asking { code: String },
    Sending,
    Done,
    Refused,
    Expired,
    Failed { message: String },
}

impl From<OfferStatus> for PairingState {
    fn from(status: OfferStatus) -> Self {
        match status {
            OfferStatus::Waiting => Self::Waiting,
            OfferStatus::Asking { code } => Self::Asking { code },
            OfferStatus::Sending => Self::Sending,
            OfferStatus::Done => Self::Done,
            OfferStatus::Refused => Self::Refused,
            OfferStatus::Expired => Self::Expired,
            OfferStatus::Failed(message) => Self::Failed { message },
        }
    }
}

fn picture(link: &str) -> Result<String, String> {
    let code = QrCode::new(link.as_bytes()).map_err(|e| e.to_string())?;
    // Black on white whatever the theme: that is what cameras read best.
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(280, 280)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build())
}

/// Shows a new code; the one before stops working.
#[tauri::command]
pub async fn pairing_start(core: State<'_, Core>) -> Result<PairingCode, String> {
    let running = core.get()?.clone();
    blocking(move || {
        let config = running.desk.settings().network.config();
        // Sharing may be off: the phone then finds this computer through the playlists.
        let card = running.playlists().ok().and_then(|p| p.address_card());
        let offer = Offer::start(&config, pairing_bundle(card)?).map_err(|e| e.to_string())?;
        let link = offer.link().to_owned();
        let image = picture(&link)?;
        discard(lock(&running.pairing).replace(offer));
        Ok(PairingCode { link, image })
    })
    .await
}

#[tauri::command]
pub fn pairing_state(core: State<'_, Core>) -> Result<PairingState, String> {
    Ok(lock(&core.get()?.pairing)
        .as_ref()
        .map_or(PairingState::Closed, |offer| offer.status().into()))
}

#[tauri::command]
pub fn pairing_answer(
    core: State<'_, Core>,
    accept: bool,
) -> Result<(), String> {
    if let Some(offer) = lock(&core.get()?.pairing).as_ref() {
        offer.answer(accept);
    }
    Ok(())
}

#[tauri::command]
pub fn pairing_stop(core: State<'_, Core>) -> Result<(), String> {
    discard(lock(&core.get()?.pairing).take());
    Ok(())
}

/// The phone's side: fetches the profile of the computer showing `link` and takes it in. The
/// interface reads everything again afterwards.
#[tauri::command]
pub async fn pairing_receive(
    app: AppHandle,
    core: State<'_, Core>,
    link: String,
) -> Result<(), String> {
    let running = core.get()?.clone();
    blocking(move || {
        let config = running.desk.settings().network.config();
        let bytes = receive_pairing(&config, &link, |code| {
            // Fails only when the window is closing.
            let _ = app.emit(CODE_EVENT, code);
        })
        .map_err(|e| e.to_string())?;
        running.desk.pair(|| apply_pairing(&bytes))?;
        let settings = running.desk.settings();
        running.session.act(|c| {
            c.configure(settings.audio.clone());
            None
        });
        running.lastfm.apply(&settings);
        // Starts again with the computer's sharing key and its playlists.
        running.restart_sharing();
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_as_long_as_the_real_ones_fits_in_a_code() {
        let link = format!("mixtape://pair/{}", "A".repeat(600));
        assert!(picture(&link).is_ok_and(|svg| svg.contains("<svg")));
    }
}
