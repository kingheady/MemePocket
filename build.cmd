@echo off
cd /d "%~dp0"
"%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /target:winexe /optimize+ /out:MemePocket.exe /r:System.Windows.Forms.dll /r:System.Drawing.dll Pocket.cs
