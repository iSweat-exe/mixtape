//! Icône de l'exécutable Windows (barre des tâches, explorateur).

fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../../assets/app/icon.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/app/icon.ico");
        res.set("ProductName", "Mixtape");
        res.set("FileDescription", "Mixtape");
        if let Err(e) = res.compile() {
            println!("cargo:warning=icône Windows non intégrée : {e}");
        }
    }
    println!("cargo:rerun-if-env-changed=MIXTAPE_UPDATE_FEED");
}
