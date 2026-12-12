fn main() {
    let ico = std::path::Path::new(r"..\Lively.UI.Rust\appicon.ico");
    if ico.exists() {
        let _ = std::fs::copy(ico, "appicon.ico");
    }
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some()
        && std::path::Path::new("appicon.ico").exists()
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("appicon.ico");
        res.set("ProductName", "Lively Studio Setup");
        res.set("FileDescription", "Lively Studio Installer");
        let _ = res.compile();
    }
}
