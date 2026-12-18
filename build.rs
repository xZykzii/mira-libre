fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=app.manifest");
        println!("cargo:rerun-if-changed=MiraLibre.ico");
        winresource::WindowsResource::new()
            .set_icon("MiraLibre.ico")
            .set_manifest_file("app.manifest")
            .set("ProductName", "Mira Libre")
            .set(
                "FileDescription",
                "Editor de miras y superposición para Windows",
            )
            .compile()
            .expect("no se pudieron compilar los recursos de Windows");
    }
}
