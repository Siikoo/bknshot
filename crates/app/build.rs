fn main() {
    const ICON: &str = "assets/bknshot.ico";
    println!("cargo:rerun-if-changed={ICON}");
    // El icono se genera con `cargo run --example icon`; sin él, se compila igualmente.
    if std::path::Path::new(ICON).exists() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(ICON);
        if let Err(e) = res.compile() {
            println!("cargo:warning=No se incrustó el icono: {e}");
        }
    }
}
