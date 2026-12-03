//! Windows executable icon (taskbar, explorer).

fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=../../assets/app/icon.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/app/icon.ico");
        res.set("ProductName", "Mixtape");
        res.set("FileDescription", "Mixtape");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Windows icon not embedded: {e}");
        }
    }
    println!("cargo:rerun-if-env-changed=MIXTAPE_UPDATE_FEED");
}
