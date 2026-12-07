fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("assets/AppIconLight.ico", "1");
        res.set_icon_with_id("assets/AppIconDark.ico", "2");
        res.compile().expect("Failed to embed Windows icons");
    }
}