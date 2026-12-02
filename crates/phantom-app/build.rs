fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icon.ico");

        // Solo incrustar requireAdministrator en release (o bajo PHANTOM_FORCE_UAC=1)
        // para permitir ejecutar `cargo test` sin elevación en desarrollo.
        let is_release = std::env::var("PROFILE").as_deref() == Ok("release");
        let force_uac = std::env::var("PHANTOM_FORCE_UAC").as_deref() == Ok("1");
        if is_release || force_uac {
            res.set_manifest_file("../../assets/app.manifest");
        }

        if let Err(e) = res.compile() {
            println!("cargo:warning=No se pudo compilar recurso Windows: {e}");
        }
    }
}
