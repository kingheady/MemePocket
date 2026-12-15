# 拾梗 · MemePocket

Windows 上的表情包选择器。按 Ctrl + Alt + M，输入「不想上班」，按 Enter 复制第一张结果，在聊天框中粘贴。

[下载 Windows x64 版](https://github.com/kingheady/MemePocket/releases/latest/download/MemePocket-v0.2.0-windows-x64.zip) · [架构与同步说明](ARCHITECTURE.md) · [旧版 v0.1.0](https://github.com/kingheady/MemePocket/releases/tag/v0.1.0)

## 开始使用

1. 从托盘退出旧版，完整解压 ZIP 后运行 MemePocket.exe，保留同目录的 WebView2Loader.dll。适用于安装了 WebView2 Runtime 的 Windows 10 / 11 x64。发布文件未签名。
2. 首次启动会读取旧版保存的图库路径，默认使用系统图片目录下的 MemePocket。也可以点击左下角的图库名切换目录，原文件不会被移动。
3. 拖入图片或点「导入」。点击「文件夹」旁的加号在当前目录下新建分类。选中某个文件夹时，图片会导入该文件夹。支持 PNG、JPG、WebP、BMP 和 GIF。
4. 搜索匹配文件名、目录和标签。右键编辑标签，例如「小猫 无语 摸鱼」。支持口语和同义词，不分析图片像素，不上传图片给模型。
5. 悬停约 0.6 秒预览，星标收藏。单击复制并隐藏。GIF 以文件形式复制，其他图片也可右键复制原文件。粘贴表现取决于聊天应用。

| 操作 | 快捷键 |
| --- | --- |
| 显示或隐藏 | Ctrl + Alt + M，冲突时依次尝试 Ctrl + Shift + M、Alt + Shift + M。以窗口底部为准 |
| 聚焦搜索 | Ctrl + F |
| 选择上一张或下一张 | ↑ / ↓ |
| 复制 | Enter |
| 返回、清空搜索或隐藏 | Esc |
| 重新计算文件哈希并扫描 | F5 |

窗口关闭时驻留托盘。单击托盘图标或再次运行程序可打开已有实例，右键托盘菜单退出。

## 多设备共用

在两台电脑的云盘客户端中同步同一个**专用文件夹**，设为本地可用，在拾梗左下角分别选择它。迁移时一并复制隐藏的 .memepocket 子目录。手机可用云盘 App 添加图片。上传、下载和离线可用性由云盘客户端负责。等文件同步完成后重新唤起或按 F5。

图片、目录和标签可以随云盘同步。收藏、最近使用和 SQLite 索引只在本机保存。没有手机原生客户端、独立云端账号或内置 WebDAV。不要同时在多端修改同一图片的标签；云盘生成的冲突副本需手动处理。

## 从源码构建

使用 Node.js 24、Rust stable 和 Windows 开发工具链。以下命令在项目根目录执行。前端必须先构建，Rust 默认启用 custom-protocol，将 dist 嵌入 EXE。GNU 工具链还需要把构建目录中的 WebView2Loader.dll 一同分发。

~~~powershell
npm ci
npm test
npm run build
cd src-tauri
cargo test --release --locked
cargo run --release --locked --features smoke
cargo build --release --locked
~~~

发布普通构建的 src-tauri/target/release/memepocket.exe。smoke 是临时图库测试，运行后自动退出，不能用测试程序替代普通构建。若要单独运行前端开发服务器，先 npm run dev，再在 src-tauri 运行 cargo run --no-default-features。

交互参考 [OhMyMeme](https://github.com/OhMyMeme/OhMyMeme) 的快捷呼出、悬停预览和点击复制流程。界面与实现独立编写。

