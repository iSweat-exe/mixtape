//! Planned services, not playable yet: Apple Music, Deezer, Tidal.
//!
//! Each has its own crate (`crates/provider-<name>`), enabled by a feature of this
//! crate. Their sign-in and playback are not written yet; they already declare their
//! sign-in modes (official first, unofficial flagged), which the settings display.
//! See `docs/providers-futurs.md`.

use mixtape_provider::Provider;

/// One instance of each planned service compiled into this binary, without credentials.
#[allow(unused_mut, clippy::vec_init_then_push)]
pub fn planned() -> Vec<Box<dyn Provider>> {
    #[allow(unused_mut, clippy::vec_init_then_push)]
    let mut list: Vec<Box<dyn Provider>> = Vec::new();
    #[cfg(feature = "applemusic")]
    list.push(Box::new(mixtape_provider_applemusic::AppleMusic::new(None)));
    #[cfg(feature = "deezer")]
    list.push(Box::new(mixtape_provider_deezer::Deezer::new(None)));
    #[cfg(feature = "tidal")]
    list.push(Box::new(mixtape_provider_tidal::Tidal::new(None)));
    list
}

#[cfg(test)]
mod tests {
    use super::planned;
    use mixtape_core::ProviderId;
    use mixtape_provider::Maturity;

    #[test]
    fn every_planned_service_is_declared() {
        let list = planned();
        for id in ProviderId::PLANNED {
            let provider = list
                .iter()
                .find(|p| p.id() == id)
                .unwrap_or_else(|| panic!("{id}: no provider declared"));
            assert_eq!(provider.maturity(), Maturity::Planned);
            assert!(
                provider.auth_modes().first().is_some_and(|m| m.official),
                "{id}: the official mode must come first"
            );
        }
    }
}
