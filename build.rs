fn main() {
    println!("cargo:rerun-if-changed=assets/icono.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/icono.ico")
        .set("ProductName", "LuckyHub")
        .set("FileDescription", "LuckyHub")
        .compile()
        .expect("no se pudo incrustar el icono");
}
