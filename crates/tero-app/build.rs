//! Embeds the app icon and version info in the Windows executable.
fn main() {
    println!("cargo:rerun-if-changed=../../packaging/windows/tero.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../packaging/windows/tero.ico");
        res.set("FileDescription", "Tero");
        res.set("ProductName", "Tero");
        if let Err(e) = res.compile() {
            panic!("embedding Windows resources: {e}");
        }
    }
}
