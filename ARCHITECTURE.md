# 表情口袋 v0.5 · 桌面架构

## 当前实现

Windows x64 桌面应用由 Tauri 2 管理窗口和系统功能。WebView2 渲染 Vue 3 界面，Vite 将 TypeScript 和 CSS 打包。Rust 通过命令处理文件、SQLite 和剪贴板。程序没有常驻 HTTP 服务，日常检索不依赖模型密钥。

~~~mermaid
flowchart TB
  UI[Vue 3 窗口与本地搜索] <-->|Tauri IPC| Core[Rust 命令]
  Core --> OS[全局热键 · 托盘 · 剪贴板]
  Core --> DB[(本机 SQLite)]
  Core <--> Library[图片 · 目录 · 标签文件]
  Library <-->|已有云盘客户端| Cloud[同步文件夹]
  Cloud <--> Other[其他设备的同步文件夹]
  Core <-->|手动同步| WebDAV[WebDAV 服务]
  Core <-->|导入贴纸| Telegram[Telegram Bot API]
~~~

| 入口 | 职责 | 数据边界 |
| --- | --- | --- |
| src/App.vue | 目录、收藏、最近、排序、预览、拖放、键盘 | 每批渲染 60 张，按需加载图片 |
| src/search.ts | 分词、词库扩展、双字片段和多词打分 | 只处理文件名、目录、标签，不做 OCR |
| src-tauri/src/main.rs | library、action、hotkey、sources 和 transfer 命令和原生事件 | 文件命令在工作线程串行执行 |
| src-tauri/src/merge.rs | 标签集合的三路合并 | 无网络、无磁盘写入 |
| src-tauri/src/smoke.rs 与 check.js | 临时图库和 WebView2 联调检查 | 仅在 smoke 特性下启用 |

## 数据与同步

- 图库是原始数据。文件夹对应真实目录，图片以 SHA-256 大写十六进制作为内容标识。相同图片的不同路径共享标签、收藏和使用时间。导入时同名同内容跳过，同名不同内容自动编号。
- 标签沿用 v0.1 的 .memepocket/大写哈希.txt，UTF-8 文本。先写临时文件再替换。改名或移动到同一图库内不会改变标签关联。
- 本机应用数据目录中的 index.sqlite 保存 config(root)、files(path, stamp, hash)、stats(hash, fav, used)。stamp 包括文件大小和修改时间。重新唤起时扫描目录，命中缓存可跳过哈希计算，F5 强制重算。图片不写进数据库。删除缓存数据库会丢失本机收藏、使用记录和路径设置。
- 选择云盘目录模式时，设备之间由已有云盘传输图库，不同步运行中的数据库。目录外的文件不会因切换图库被迁移或删除。云盘占位文件可能因首次哈希计算而被下载。

### 并发修改示例

打开标签编辑器时记录基线「猫 摸鱼」。本机改为「猫 下班」，保存时磁盘已经变为「猫 摸鱼 周五」。比较三个集合后保留「猫 下班 周五」。原标签任一侧删除即删除，新增取并集。只在保存时已观察到磁盘变化的情况下执行合并。离线同时保存、同步延迟和云盘创建的冲突文件无法依靠此逻辑完全解决。

## WebDAV v1 实现

表情口袋使用 [WebDAV](https://www.rfc-editor.org/rfc/rfc4918) 作为可选的手动同步通道。HTTP 客户端仅在触发操作时创建，禁止跳转，远程地址要求 HTTPS，测试用环回地址可用 HTTP。账号采用 Basic 认证，密码不写入配置。手机原生客户端暂未实现。

~~~mermaid
sequenceDiagram
  participant A as 设备 A
  participant D as WebDAV
  participant B as 设备 B
  A->>D: MKCOL MemePocket-v1/ 并读取 index.json
  A->>D: 上传缺失对象，名称为内容的 SHA-256
  A->>D: 条件 PUT 清单
  B->>D: 读取清单及 ETag
  B->>D: 下载本地缺少的对象
  B->>B: 校验内容，创建文件并更新标签与收藏
  B->>D: 有本地变化时条件 PUT 合并后的清单
~~~

- src-tauri/src/dav.rs 实现协议。index.json 含 version 和 items。每条记录以大写 SHA-256 为键，值包含 paths、tags、fav。路径按正斜线分隔。清单上限 8 MiB，最多三万条路径，每张图最多 32 MiB。首次同步以内容去重，已有内容直接复用。
- 先取得远端快照，再扫描本机并计算哈希。以服务器地址、用户名和本机图库路径区分 SQLite 的 sync_base 基线。双方都修改标签时执行三路合并。收藏在第一次取并集，之后本机未修改时采用远端状态。
- 创建对象时用 If-None-Match 防止覆盖。首次写清单要求不存在，后续必须匹配读取到的强 ETag。遇到 412 停止提交并提示重新同步。网络失败和 5xx 最多尝试三次。未完成时可能留有未被清单引用的对象或已下载的本地图片。重新同步会重新核对并复用。单个对象从头重试，不做字节断点续传。
- 文件名限制 Windows 保留字、绝对路径、冒号、路径回退及隐藏目录。冲突使用哈希前缀和编号保留两张原图。下载时按 SHA-256 校验。同步以新增为主，不自动删除旧路径，不做服务器垃圾回收。文件上传到可信服务器后以原始内容存储，无端到端加密。

## 导入模块

- src/Transfer.vue 提供来源目录选择、链接导入、连接测试、同步进度和结果。Rust 通过 sources 和 transfer 命令响应。SQLite 的 imports 表记录导出目录。收藏读取使用独立的 client_locations 表记录手选的本机账号路径。
- src-tauri/src/transfer.rs 与 signature.rs 根据文件头识别格式并检查尺寸。ZIP 逐条读取，忽略符号链接和越界条目，仅由目标目录、清理后的文件名和哈希生成输出路径。按目标目录去重，批量导入不复制源目录树。
- Telegram 链接只提取包名，使用官方 [getStickerSet](https://core.telegram.org/bots/api#getstickerset) 和 [getFile](https://core.telegram.org/bots/api#getfile) 请求贴纸。动态格式优先选静态预览。QQ 和微信仅支持本地可读文件，不依赖账号密钥。

### QQ 和微信收藏读取

- src/Favorites.vue 与 src-tauri/src/favorites.rs 负责账号选择、预览和导入。前端显示掩码账号，向后端提交路径摘要。Rust 重新匹配已发现的候选目录，只遍历指定目录。QQ 排除接收图片和商城目录，微信区分自定义表情与本机缓存。不会尝试获取账号密钥。
- 候选图片根据魔数和图像尺寸过滤。图库索引、当前候选项和最终写入都按内容哈希去重。图片缩略图按页加载。点击导入时重新验证来源、目标图库和原始字节哈希，避免预览后文件被替换。
- 截图和剪贴板位图在用户主动粘贴时读取。切图在本机 Canvas 中完成，结果按 PNG 预览。没有后台剪贴板监控。退出弹窗会清理候选会话。
- 账号定位只代表本地目录可见，不表明账号在线或云端收藏完整。smoke 特性会构造两份模拟账号、重复文件、不可读样本和已入库图片，测试勾选、翻查结果、导入方向与增量去重，不使用真实账号。

## QQ 定位与本地回收站

- favorites.rs 根据 Windows 固定磁盘和系统文档路径生成候选账号目录。只枚举盘根及符合规则的一级文件夹，按规范化路径去重。QQ 个人表情从 personal_emoji/Ori 读取，过滤缩略图。默认单元测试不读取真实账号。仅在本机明确需要只读验证时执行 cargo test --release local_qq_check -- --ignored --nocapture。该测试只报告合计数量，不导出文件。
- trash.rs 先检查当前图库、路径边界、文件哈希与目标文件夹完整内容。单张与多张按文件操作，文件夹在检查后作为整体移动。每批写入 record.json，使用 Windows MoveFileW 完成同图库移动，目标冲突时拒绝覆盖。多张移动中断时尝试回滚，未回滚的项目保留在回收站内。
- WebDAV 下载前从当前图库回收站生成路径与哈希的排除集合。该机制仅影响当前图库，不向服务器发出删除请求。恢复文件后解除相应排除。

## 后续方向

优先补齐真实 WebDAV 服务兼容性测试、增量目录监听和缩略图缓存。后续再引入跨设备删除标记、移动路径跟踪、移动端分享入口和可选的本地 OCR。以上功能尚未发布。


## 发布检查

运行 README 的测试和构建命令。在非沙箱 Windows 桌面验证快捷键、托盘恢复、静图剪贴板与 GIF 文件粘贴。用两台实际设备确认云盘双向传播。测试构建只覆盖本机同步目录行为，不能代表云端传输成功。




