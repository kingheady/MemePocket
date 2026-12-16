use super::*;
use tauri::Listener;
pub fn root() -> PathBuf {
    std::env::temp_dir().join(format!("memepocket-check-{}", std::process::id()))
}
pub fn run(app: &AppHandle) -> R<()> {
    let dir = root().join("图库");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("摸鱼.png"), include_bytes!("../icons/icon.png"))?;
    for name in [
        "Tencent Files/123/nt_qq/nt_data/Emoji/personal_emoji/Ori",
        "WeChat Files/demo/FileStorage/CustomEmotion",
    ] {
        let export = if name.starts_with("Tencent") {
            root().join("drive/qqchat").join(name)
        } else {
            root().join("docs").join(name)
        };
        if name.starts_with("Tencent") {
            let thumb = export.parent().unwrap().join("Thumb");
            fs::create_dir_all(&thumb)?;
            fs::write(thumb.join("other.png"), include_bytes!("../icons/icon.png"))?;
        }
        fs::create_dir_all(&export)?;
        fs::write(export.join("demo.dat"), include_bytes!("../icons/icon.png"))?;
        let color = if name.starts_with("Tencent") { 32 } else { 96 };
        let img = image::RgbaImage::from_pixel(32, 32, image::Rgba([color, 128, 240, 255]));
        img.save_with_format(export.join("new.dat"), image::ImageFormat::Png)?;
        img.save_with_format(export.join("duplicate.png"), image::ImageFormat::Png)?;
        fs::write(export.join("encrypted.dat"), b"not a plain image")?;
        fs::create_dir_all(export.join("Thumb"))?;
        fs::write(
            export.join("Thumb/small.png"),
            include_bytes!("../icons/icon.png"),
        )?;
        fs::write(export.join("cache.db"), b"ignored")?;
    }
    let handle = app.clone();
    app.listen("check-result", move |e| {
        println!("CHECK {}", e.payload());
        handle.exit(if e.payload().contains("PASS") { 0 } else { 1 });
    });
    let win = app.get_webview_window("main").unwrap();
    win.hide()?;
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        let _ = win.eval(include_str!("check.js"));
        std::thread::sleep(std::time::Duration::from_secs(75));
        handle.exit(2);
    });
    Ok(())
}
