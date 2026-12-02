//! Icône et informations de version de l'exécutable Windows, et clé publique de
//! vérification de la charge utile.

fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../../assets/app/icon.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/app/icon.ico");
        res.set("ProductName", "Mixtape");
        res.set("FileDescription", "Installeur de Mixtape");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icône Windows non intégrée : {e}");
        }
    }
    // Clé publique ed25519 (hexadécimal, 32 octets) lue à la compilation : sans
    // elle, l'installeur est une version de développement qui n'exige pas de signature.
    println!("cargo:rerun-if-env-changed=MIXTAPE_SIGNING_PUBKEY");
}
