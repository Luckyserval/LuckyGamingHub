fn main() {
    println!("cargo:rerun-if-changed=assets/icono.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/icono.ico")
        .set("ProductName", "LuckyGamingHub")
        .set("FileDescription", "LuckyGamingHub")
        .compile()
        .expect("no se pudo incrustar el icono");
}
