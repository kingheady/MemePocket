use super::*;
use tauri::Listener;
pub fn root() -> PathBuf {
    std::env::temp_dir().join(format!("memepocket-check-{}", std::process::id()))
}
pub fn run(app: &AppHandle) -> R<()> {
    let dir = root().join("图库");
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("摸鱼.png"), include_bytes!("../icons/icon.png"))?;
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
        std::thread::sleep(std::time::Duration::from_secs(15));
        handle.exit(2);
    });
    Ok(())
}
