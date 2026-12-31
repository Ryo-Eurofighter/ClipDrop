fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "ClipDrop");
        res.set("FileDescription", "ClipDrop — Local clip & screenshot sender for Android");
        let _ = res.compile();
    }
}
