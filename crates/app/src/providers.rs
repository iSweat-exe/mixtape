//! Services prévus, pas encore jouables : Apple Music, Deezer, Tidal.
//!
//! Chacun a son crate (`crates/provider-<nom>`), activé par une feature de ce
//! crate-ci. Leur connexion et leur lecture ne sont pas écrites ; ils déclarent
//! déjà leurs modes de connexion (officiel d'abord, non officiel signalé), ce
//! que les réglages affichent. Voir `docs/providers-futurs.md`.

use mixtape_provider::Provider;

/// Un exemplaire de chaque service prévu compilé dans ce binaire, sans identifiants.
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
                .unwrap_or_else(|| panic!("{id} : aucun provider déclaré"));
            assert_eq!(provider.maturity(), Maturity::Planned);
            assert!(
                provider.auth_modes().first().is_some_and(|m| m.official),
                "{id} : le mode officiel vient en premier"
            );
        }
    }
}
