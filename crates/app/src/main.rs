use mixtape_core::ProviderId;

/// Providers compilés dans ce binaire (activés par les features Cargo).
const PROVIDERS: &[ProviderId] = &[
    #[cfg(feature = "spotify")]
    mixtape_spotify::ID,
    #[cfg(feature = "ytmusic")]
    mixtape_ytmusic::ID,
    #[cfg(feature = "soundcloud")]
    mixtape_soundcloud::ID,
];

fn main() {
    let names: Vec<_> = PROVIDERS.iter().map(|p| p.as_str()).collect();
    println!(
        "mixtape {} — providers : {}",
        env!("CARGO_PKG_VERSION"),
        names.join(", ")
    );
}
