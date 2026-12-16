# 表情口袋 · MemePocket

Windows 上的表情包选择器。按 Ctrl + Alt + M，输入「不想上班」，按 Enter 复制第一张结果，在聊天框中粘贴。

[下载 Windows x64 版](https://github.com/kingheady/MemePocket/releases/latest/download/MemePocket-v0.3.0-windows-x64.zip) · [架构与同步说明](ARCHITECTURE.md) · [旧版 v0.1.0](https://github.com/kingheady/MemePocket/releases/tag/v0.1.0)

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

## 批量导入

从左侧「批量导入」选择来源。导入会复制图片，原目录保持不变。请只选择专门存放表情的目录，程序会递归检查其中的文件。

| 来源 | 操作 | 限制 |
| --- | --- | --- |
| QQ、微信 | 选择识别到的候选目录并点「一键导入」，或第一次手动指定导出文件夹。成功后记住这个目录。 | 只支持能直接读取的图片。客户端版本、账号目录和存储位置会影响识别。不会解密缓存、读取聊天数据库或从账号拉取云端收藏。 |
| Telegram | 粘贴 t.me/addstickers/… 或 t.me/addemoji/… 链接，输入自己的 Bot Token，点击「导入贴纸包」。 | 使用 [Telegram Bot API](https://core.telegram.org/bots/api#getstickerset)。动态和视频贴纸仅取静态缩略图，缺少预览的项目会跳过。 |
| 三种来源通用 | 选择文件夹或 ZIP。Telegram Desktop 导出后请只选 stickers 子目录。 | 无须令牌。支持可识别的无后缀图片，无法解码、超限或加密的文件会跳过。 |

导入后在 QQ、微信、Telegram 文件夹中查看，在线贴纸包按短名分组。相同目标文件夹内按内容去重。每张图片最多 32 MiB，单批处理上限 1 GiB，目录和压缩包建议控制在一万项内。中断时已落盘的图片会保留，可重复导入。

## 多设备同步

### 手动 WebDAV

1. 在自己的 HTTPS WebDAV 服务中准备一个专用目录。服务端需要支持 MKCOL、GET、PUT、强 ETag 和条件写入。建议先用一个小图库验证兼容性。
2. 在 A 电脑点「多端同步」，填写完整目录地址、账号和应用密码。「测试连接」会创建 MemePocket-v1 子目录并检查清单。「立即同步」才会上传图片与元数据。
3. 在 B 电脑选择独立的本地图库，使用相同的 WebDAV 目录并点「立即同步」。B 端有修改时，先在 B 同步，然后在 A 同步。

**同步是双向增量合并。** 处理图片、图片所在的目录、标签和收藏。最近使用和空目录不传输。不会传播文件删除。移动或重命名后，旧路径可能重新出现。同名异图分别保留。发生并发写入冲突后，请再点一次同步。

应用只保存服务器地址和账号，密码和 Bot Token 只在当前弹窗中使用。WebDAV 服务端能读取图片及清单内容，请使用可信服务。没有后台自动上传，也没有原生手机端。

### 已有云盘客户端

也可让两台电脑直接打开同一个云盘同步目录，确保原图和 .memepocket 标签目录都已下载。重新唤起或按 F5 刷新。这种方式不传输收藏和最近使用记录。同一图库建议只选一种同步方式。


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



