fn main() {
    println!("cargo:rerun-if-changed=assets/icon/icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon/icon.ico");
        res.set("ProductName", "FantasyGenerator");
        res.set("FileDescription", "FantasyGenerator — fantasy map editor");
        if let Err(e) = res.compile() {
            println!("cargo:warning=Windows icon embedding failed: {e}");
        }
    }
}
