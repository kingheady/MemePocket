//! Reversible moves within the selected library only. Purge only verified trash entries.
use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    os::windows::{ffi::OsStrExt, fs::MetadataExt},
};
#[derive(Deserialize, Serialize, Clone)]
pub struct FileRef {
    path: String,
    hash: String,
}
#[derive(Deserialize)]
pub struct Request {
    root: String,
    folder: String,
    files: Vec<FileRef>,
}
#[derive(Deserialize, Serialize)]
struct Record {
    folder: String,
    files: BTreeMap<String, String>,
}
#[derive(Serialize)]
pub struct Row {
    id: String,
    label: String,
    count: usize,
}
fn valid(s: &str) -> bool {
    !s.is_empty() && s.split('\\').all(transfer::component)
}
fn safe(root: &Path, p: &Path) -> R<()> {
    inside(root, p)?;
    for part in p.ancestors().take_while(|x| *x != root) {
        let m = fs::symlink_metadata(part)?;
        if m.file_attributes() & 0x400 != 0 {
            return Err("不移动链接或云盘占位文件，请使用本地图库".into());
        }
    }
    if p.canonicalize()?.components().any(|c| {
        matches!(
            c.as_os_str().to_string_lossy().to_lowercase().as_str(),
            "personal_emoji"
                | "tencent files"
                | "wechat files"
                | "xwechat_files"
                | "customface"
                | "customemotion"
        )
    }) {
        return Err("不能删除客户端来源目录中的文件，请先导入独立图库".into());
    }
    Ok(())
}
fn folder_files(root: &Path, folder: &str) -> R<BTreeMap<String, String>> {
    if !valid(folder) {
        return Err("不能删除图库根目录或隐藏目录".into());
    }
    let p = root.join(folder);
    safe(root, &p)?;
    if !p.is_dir() {
        return Err("文件夹已变化".into());
    }
    let mut seen = BTreeMap::new();
    for e in walkdir::WalkDir::new(&p).follow_links(false) {
        let e = e?;
        let path = e.path();
        safe(root, path)?;
        let key = text(path.strip_prefix(root)?).replace('/', "\\");
        if !valid(&key)
            || (!e.file_type().is_dir() && (!e.file_type().is_file() || !supported(path)))
        {
            return Err("文件夹包含其他文件或隐藏项目，请先移出它们".into());
        }
        if e.file_type().is_file() {
            seen.insert(key, hash(path)?);
        }
    }
    Ok(seen)
}
fn bin(root: &Path, create: bool) -> R<PathBuf> {
    let mut p = root.to_path_buf();
    for name in [".memepocket", "trash"] {
        p.push(name);
        if !p.try_exists()? {
            if !create {
                return Ok(root.join(".memepocket/trash"));
            }
            fs::create_dir(&p)?
        }
        if !p.is_dir() {
            return Err("回收站路径不可用".into());
        }
        inside(root, &p)?;
        if fs::symlink_metadata(&p)?.file_attributes() & 0x400 != 0 {
            return Err("回收站不能使用链接目录".into());
        }
    }
    Ok(p)
}
fn move_item(a: &Path, b: &Path) -> R<()> {
    // MoveFileW refuses to replace an existing file even in a race.
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileW(src: *const u16, dst: *const u16) -> i32;
    }
    fn wide(p: &Path) -> Vec<u16> {
        p.as_os_str().encode_wide().chain([0]).collect()
    }
    let src = wide(a);
    let dst = wide(b);
    if unsafe { MoveFileW(src.as_ptr(), dst.as_ptr()) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(())
}
fn targets(record: &Record) -> Vec<String> {
    if record.folder.is_empty() {
        record.files.keys().cloned().collect()
    } else {
        vec![record.folder.clone()]
    }
}
fn recycle(root: &Path, req: Request) -> R<String> {
    if text(root) != req.root {
        return Err("图库已切换，请重新选择".into());
    }
    let mut files = BTreeMap::new();
    for item in req.files {
        let p = PathBuf::from(&item.path);
        let rel = text(p.strip_prefix(root)?).replace('/', "\\");
        if !valid(&rel) || !supported(&p) || !p.is_file() {
            return Err("只能删除当前图库中的表情".into());
        }
        safe(root, &p)?;
        if !req.folder.is_empty() && !Path::new(&rel).starts_with(&req.folder) {
            return Err("选择内容与文件夹不符".into());
        }
        if req.folder.is_empty() && hash(&p)? != item.hash {
            return Err("图片内容已变化，请刷新后再删除".into());
        }
        files.insert(rel, item.hash);
    }
    if req.folder.is_empty() {
        if files.is_empty() {
            return Err("没有选择图片".into());
        }
    } else if folder_files(root, &req.folder)? != files {
        return Err("文件夹内容已变化，请刷新后再删除".into());
    }
    let rec = Record {
        folder: req.folder,
        files,
    };
    let base = bin(root, true)?;
    let id = now().to_string();
    let d = base.join(&id);
    fs::create_dir(&d)?;
    let mut m = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(d.join("record.json"))?;
    m.write_all(&serde_json::to_vec(&rec)?)?;
    m.sync_all()?;
    drop(m);
    let mut moved: Vec<(PathBuf, PathBuf)> = vec![];
    for (i, key) in targets(&rec).iter().enumerate() {
        let a = root.join(key);
        let b = d.join(i.to_string());
        if let Err(e) = move_item(&a, &b) {
            for (src, dst) in moved.iter().rev() {
                let _ = move_item(dst, src);
            }
            return Err(format!("移动失败，请刷新图库并检查回收站。{e}").into());
        }
        moved.push((a, b));
    }
    Ok(id)
}
fn records(root: &Path) -> R<Vec<(PathBuf, Record)>> {
    let p = bin(root, false)?;
    if !p.is_dir() {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for entry in fs::read_dir(p)? {
        let e = entry?;
        let d = e.path();
        if !e.file_type()?.is_dir()
            || !e
                .file_name()
                .to_string_lossy()
                .bytes()
                .all(|c| c.is_ascii_digit())
        {
            continue;
        }
        let file = d.join("record.json");
        if !file.is_file() || safe(root, &d).is_err() || safe(root, &file).is_err() {
            continue;
        }
        let Ok(rec) = serde_json::from_slice::<Record>(&fs::read(file)?) else {
            continue;
        };
        if (!rec.folder.is_empty() && !valid(&rec.folder))
            || rec
                .files
                .keys()
                .any(|k| !valid(k) || !supported(Path::new(k)))
        {
            continue;
        }
        if targets(&rec)
            .iter()
            .enumerate()
            .any(|(i, _)| d.join(i.to_string()).exists())
        {
            out.push((d, rec))
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(out)
}
pub fn exclusions(root: &Path) -> R<BTreeSet<(String, String)>> {
    let mut set = BTreeSet::new();
    for (d, r) in records(root)? {
        for (i, (path, h)) in r.files.iter().enumerate() {
            if !r.folder.is_empty() || d.join(i.to_string()).exists() {
                set.insert((path.replace('\\', "/").to_lowercase(), h.clone()));
            }
        }
    }
    Ok(set)
}

pub fn init_skips(c: &Connection) -> R<()> {
    c.execute_batch("CREATE TABLE IF NOT EXISTS local_skips (digest TEXT PRIMARY KEY)")?;
    Ok(())
}
fn fingerprint(root: &Path, key: &str, h: &str) -> String {
    transfer::digest(
        format!(
            "{}\n{}\n{}",
            text(root).to_lowercase(),
            key.replace('\\', "/").to_lowercase(),
            h
        )
        .as_bytes(),
    )
}
pub fn skipped(c: &Connection, root: &Path, key: &str, h: &str) -> R<bool> {
    Ok(c.query_row(
        "SELECT EXISTS(SELECT 1 FROM local_skips WHERE digest=?1)",
        [fingerprint(root, key, h)],
        |row| row.get(0),
    )?)
}
fn skip(c: &Connection, root: &Path, key: &str, h: &str) -> R<()> {
    c.execute(
        "INSERT OR IGNORE INTO local_skips VALUES (?1)",
        [fingerprint(root, key, h)],
    )?;
    Ok(())
}

pub fn rename_folder(c: &mut Connection, root: &Path, folder: &str, name: &str) -> R<String> {
    if !valid(folder) || !transfer::component(name) || name.trim() != name {
        return Err("文件夹名无效，请检查长度、空格或特殊字符".into());
    }
    let p = root.join(folder);
    safe(root, &p)?;
    if !p.is_dir() {
        return Err("文件夹已变化，请刷新".into());
    }
    let dest = p.with_file_name(name);
    if p == dest {
        return Ok(folder.to_owned());
    }
    if dest.try_exists()? {
        return Err("已有同名文件或文件夹，请换个名字".into());
    }
    let tx = c.transaction()?;
    init_skips(&tx)?;
    for e in walkdir::WalkDir::new(&p).follow_links(false) {
        let e = e?;
        safe(root, e.path())?;
        if e.file_type().is_file() && supported(e.path()) {
            skip(
                &tx,
                root,
                &text(e.path().strip_prefix(root)?),
                &hash(e.path())?,
            )?;
        }
    }
    move_item(&p, &dest)?;
    tx.commit()?;
    Ok(text(dest.strip_prefix(root)?))
}
fn purge(c: &mut Connection, root: &Path, id: &str) -> R<()> {
    let (d, r) = verified(root, id)?;
    let keys = targets(&r);
    let tx = c.transaction()?;
    init_skips(&tx)?;
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    for entry in fs::read_dir(&d)? {
        let path = entry?.path();
        if path == d.join("record.json") {
            continue;
        }
        let index = path
            .file_name()
            .unwrap()
            .to_str()
            .ok_or("未知项目")?
            .parse::<usize>()?;
        if index >= keys.len() || path != d.join(index.to_string()) {
            return Err("回收站含未知项目".into());
        }
        safe(root, &path)?;
        if r.folder.is_empty() {
            let key = &keys[index];
            skip(&tx, root, key, &r.files[key])?;
            files.push((path, &r.files[key]));
        } else {
            for e in walkdir::WalkDir::new(&path)
                .contents_first(true)
                .follow_links(false)
            {
                let e = e?;
                safe(root, e.path())?;
                if e.file_type().is_dir() {
                    dirs.push(e.into_path());
                    continue;
                }
                let key = text(&Path::new(&r.folder).join(e.path().strip_prefix(&path)?))
                    .replace('/', "\\");
                let h = r.files.get(&key).ok_or("回收站内容已变化")?;
                skip(&tx, root, &key, h)?;
                files.push((e.into_path(), h));
            }
        }
    }
    for (p, h) in &files {
        if hash(p)? != **h || fs::metadata(p)?.permissions().readonly() {
            return Err("文件已变化或只读".into());
        }
    }
    tx.commit()?;
    for (p, _) in files {
        safe(root, &p)?;
        fs::remove_file(p)?;
    }
    for p in dirs {
        safe(root, &p)?;
        fs::remove_dir(p)?;
    }
    let record = d.join("record.json");
    safe(root, &record)?;
    fs::remove_file(record)?;
    fs::remove_dir(d)?;
    Ok(())
}
fn verified(root: &Path, id: &str) -> R<(PathBuf, Record)> {
    let (d, r) = records(root)?
        .into_iter()
        .find(|(d, _)| d.file_name() == Some(std::ffi::OsStr::new(id)))
        .ok_or("这一批已恢复或不可用")?;

    for (i, key) in targets(&r).iter().enumerate() {
        let a = d.join(i.to_string());
        if !a.try_exists()? {
            continue;
        }
        safe(root, &a)?;
        if r.folder.is_empty() {
            if !a.is_file() || hash(&a)? != r.files[key] {
                return Err("回收站文件已变化".into());
            }
        } else {
            let mut expected = BTreeMap::new();
            for (path, h) in &r.files {
                expected.insert(
                    text(&Path::new("0").join(Path::new(path).strip_prefix(key)?)),
                    h.clone(),
                );
            }
            if folder_files(&d, "0")? != expected {
                return Err("回收站文件夹已变化".into());
            }
        }
    }
    Ok((d, r))
}
fn restore(root: &Path, id: &str) -> R<()> {
    let (d, r) = verified(root, id)?;
    let mut plan = vec![];
    for (i, key) in targets(&r).iter().enumerate() {
        let a = d.join(i.to_string());
        if !a.try_exists()? {
            continue;
        }
        safe(root, &a)?;
        let b = root.join(key);
        if b.try_exists()? {
            return Err("原位置已有同名项目，请先改名或移走，再恢复".into());
        }
        let mut at = root.to_path_buf();
        for part in Path::new(key).parent().unwrap().components() {
            at.push(part);
            if !at.try_exists()? {
                fs::create_dir(&at)?
            }
            safe(root, &at)?;
        }
        plan.push((a, b));
    }
    for (a, b) in plan {
        move_item(&a, &b)?
    }
    Ok(())
}
fn command(app: &AppHandle, req: Request, op: &str, id: &str) -> R<Vec<Row>> {
    let _guard = LOCK.lock().map_err(|_| "图库繁忙")?;
    let root = current(&db(app)?, app)?;
    if text(&root) != req.root {
        return Err("图库已切换，请刷新".into());
    }
    match op {
        "recycle" => {
            recycle(&root, req)?;
        }
        "purge" => purge(&mut db(app)?, &root, id)?,
        "restore" => restore(&root, id)?,
        "list" => {}
        _ => return Err("无效的回收站操作".into()),
    }
    Ok(records(&root)?
        .into_iter()
        .map(|(d, r)| {
            let id = d.file_name().unwrap().to_string_lossy().into_owned();
            let label = if r.folder.is_empty() {
                r.files.keys().next().cloned().unwrap_or_default()
            } else {
                format!("文件夹 · {}", r.folder)
            };
            Row {
                id,
                label,
                count: r.files.len(),
            }
        })
        .collect())
}
#[tauri::command]
pub async fn trash(
    app: AppHandle,
    req: Request,
    op: String,
    id: String,
) -> Result<Vec<Row>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        command(&app, req, &op, &id).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn setup(tag: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("pocket-bin-{}-{tag}-{}", std::process::id(), now()));
        fs::create_dir_all(d.join("收藏/动物")).unwrap();
        fs::write(d.join("收藏/动物/cat.gif"), b"GIF89a").unwrap();
        d
    }
    pub(super) fn request(d: &Path, folder: &str) -> Request {
        let p = d.join("收藏/动物/cat.gif");
        Request {
            root: text(d),
            folder: folder.into(),
            files: vec![FileRef {
                path: text(&p),
                hash: hash(&p).unwrap(),
            }],
        }
    }
    #[test]
    fn folder_restore() -> R<()> {
        let d = setup("folder");
        let id = recycle(&d, request(&d, "收藏"))?;
        assert!(!d.join("收藏").exists());
        assert_eq!(exclusions(&d)?.len(), 1);
        restore(&d, &id)?;
        assert!(d.join("收藏/动物/cat.gif").is_file());
        assert!(records(&d)?.is_empty());
        Ok(())
    }
    #[test]
    fn batch_without_overwrite() -> R<()> {
        let d = setup("batch");
        let p = d.join("x.jpg");
        fs::write(&p, b"second")?;
        let mut r = request(&d, "");
        r.files.push(FileRef {
            path: text(&p),
            hash: hash(&p)?,
        });
        let id = recycle(&d, r)?;
        assert_eq!(exclusions(&d)?.len(), 2);
        fs::write(&p, b"new")?;
        assert!(restore(&d, &id).is_err());
        assert_eq!(fs::read(&p)?, b"new");
        fs::rename(&p, d.join("new.jpg"))?;
        restore(&d, &id)?;
        assert_eq!(fs::read(p)?, b"second");
        Ok(())
    }
    #[test]
    fn reject_unsafe() -> R<()> {
        let d = setup("guard");
        let mut req = request(&d, "");
        req.files[0].hash = "stale".into();
        assert!(recycle(&d, req).is_err());
        for f in ["..", ".memepocket", "C:\\", "收藏\\.."] {
            assert!(recycle(&d, request(&d, f)).is_err())
        }
        fs::write(d.join("收藏/readme.txt"), b"keep")?;
        assert!(recycle(&d, request(&d, "收藏")).is_err());
        assert!(d.join("收藏/动物/cat.gif").is_file());
        Ok(())
    }
}

#[cfg(test)]
mod operations {
    use super::*;
    #[test]
    fn purge_checked() -> R<()> {
        let root = super::tests::setup("purge");
        let mut c = Connection::open_in_memory()?;
        let req = super::tests::request(&root, "收藏");
        let h = req.files[0].hash.clone();
        let id = recycle(&root, req)?;
        let d = bin(&root, false)?.join(&id);
        let extra = d.join("0/other.gif");
        fs::write(&extra, b"unknown")?;
        assert!(purge(&mut c, &root, &id).is_err());
        assert!(purge(&mut c, &root, "..").is_err());
        assert!(d.join("0/动物/cat.gif").exists());
        fs::remove_file(extra)?;
        fs::create_dir_all(root.join("收藏/动物"))?;
        fs::write(root.join("收藏/动物/cat.gif"), b"new")?;
        purge(&mut c, &root, &id)?;
        assert!(skipped(&c, &root, "收藏/动物/cat.gif", &h)?);
        assert!(!skipped(&c, &root, "收藏/动物/cat.gif", "other")?);
        assert!(!d.exists());
        assert_eq!(fs::read(root.join("收藏/动物/cat.gif"))?, b"new");
        let id = recycle(&root, super::tests::request(&root, ""))?;
        purge(&mut c, &root, &id)?;
        assert!(records(&root)?.is_empty());
        Ok(())
    }
    #[test]
    fn rename_checked() -> R<()> {
        let root = super::tests::setup("name");
        let mut c = Connection::open_in_memory()?;
        let p = root.join("收藏/动物/cat.gif");
        let h = hash(&p)?;

        fs::create_dir(root.join("已有"))?;
        for name in ["已有", "CON", "../oops", "a:b", ""] {
            assert!(rename_folder(&mut c, &root, "收藏", name).is_err());
        }
        assert!(rename_folder(&mut c, &root, "", "xx").is_err());
        assert!(rename_folder(&mut c, &root, "..", "xx").is_err());
        assert_eq!(rename_folder(&mut c, &root, "收藏", "猫猫")?, "猫猫");
        assert_eq!(hash(&root.join("猫猫/动物/cat.gif"))?, h);
        assert!(!p.exists());
        assert!(skipped(&c, &root, "收藏/动物/cat.gif", &h)?);
        assert_eq!(
            rename_folder(&mut c, &root, "猫猫\\动物", "小动物")?,
            "猫猫\\小动物"
        );
        assert!(root.join("猫猫/小动物/cat.gif").is_file());
        Ok(())
    }
}
