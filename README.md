# 拾梗 · MemePocket

Windows 表情包管理器。按 Ctrl + Alt + M，输入心情或关键词，回车复制第一张，切回聊天框粘贴。

[下载免安装版](https://github.com/kingheady/MemePocket/releases/latest/download/MemePocket.exe) · 适用于装有 .NET Framework 4.5 或更高版本的 Windows 10 / 11。首版未做代码签名。

## 用法

- 启动后拖入 PNG、JPG、JPEG、BMP、GIF，或点「导入图片」。导入会复制文件，同名异图自动编号。默认图库为系统图片目录中的 MemePocket。
- 左侧新建文件夹，选中分类后导入。已有目录可从「··· → 切换图库」直接打开。选择「全部表情」时导入到根目录。移动、改名用「··· → 打开文件夹」，完成后按 F5。
- 单击复制图片，右键编辑搜索标签或复制原文件。GIF 用静态缩略图，复制时保留原文件，粘贴效果取决于聊天软件。
- 关闭窗口或按 Esc 隐藏。双击托盘图标也能唤起。通过「··· → 退出拾梗」彻底退出。

## 让多台电脑共用图库

在云盘内建一个专用文件夹，将图片、分类和已有的 .memepocket 子目录一起放入。等云盘同步完成，每台电脑都将该目录设为本地可用，再分别打开拾梗切换到它。切换只更改路径，不会自动迁移旧图库。按 F5 或重新唤起时扫描变化。扫描会读取原图，在线占位文件可能触发下载。

图片以 SHA-256 关联 UTF-8 标签文件，相同内容共享标签。改名或移动到同一图库内的其他分类仍保留标签。保存前检测本地变化，临时文件写完再替换。避免多端同时改同一张图的标签，云盘冲突副本需手动合并。没有独立同步服务器、自动冲突合并或手机客户端。手机可通过云盘查看或添加图片。

## 实现与测试

C# / WinForms / System.Drawing / Win32 RegisterHotKey。程序不调用模型或自行上传图库。搜索使用路径、标签、连续双字片段与内置同义词，例如「不想上班」可匹配「摆烂」。随机文件名的图片建议先标注，未实现 OCR 或视觉识别。

在 64 位 Windows 上运行 build.cmd 生成 MemePocket.exe，无需 NuGet。PowerShell 中可执行以下自测，测试目录与预览图会保留在当前目录。

~~~powershell
& "$env:SystemRoot\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /codepage:65001 /out:test.exe /r:System.Windows.Forms.dll /r:System.Drawing.dll Pocket.cs
.\test.exe --test
~~~

自测覆盖同名去重、同名异图、标签更新、改名、搜索、目录扫描、窗口与网格筛选。真实多机同步和不同聊天客户端的粘贴行为需要在相应环境验证。
