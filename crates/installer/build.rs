//! Icon and version information of the Windows executable, and the public key used to
//! verify the payload.

fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../../assets/app/icon.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/app/icon.ico");
        res.set("ProductName", "Mixtape");
        res.set("FileDescription", "Mixtape installer");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Windows icon not embedded: {e}");
        }
    }
    // Ed25519 public key (hex, 32 bytes) read at compile time. Without it, the installer
    // is a development build that does not require a signature.
    println!("cargo:rerun-if-env-changed=MIXTAPE_SIGNING_PUBKEY");
}
