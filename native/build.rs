fn main() {
    // Иконка и сведения о файле для Проводника.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "World Clock Widget");
        res.set("FileDescription", "World Clock Widget");
        res.compile().expect("winresource");
    }
}
