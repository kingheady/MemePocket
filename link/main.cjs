const { app, BrowserWindow, ipcMain } = require("electron");
const os = require("node:os"),
  fs = require("node:fs"),
  path = require("node:path");
const { start } = require("./server.cjs");
const pos = process.argv.indexOf("--library");
const root = pos > 0 ? process.argv[pos + 1] : "";
let session, win;
const { addresses } = require("./interfaces.cjs");
app.whenReady().then(async () => {
  win = new BrowserWindow({
    width: 450,
    height: 540,
    resizable: false,
    title: "表情口袋 · 手机互连",
    autoHideMenuBar: true,
    webPreferences: {
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
      preload: path.join(__dirname, "preload.cjs"),
    },
  });
  win.removeMenu();
  win.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
  win.webContents.on("will-navigate", (e) => e.preventDefault());
  ipcMain.handle("options", () => ({ addresses: addresses(), root }));
  ipcMain.handle("pair", async (e, ip) => {
    if (
      session ||
      e.sender !== win.webContents ||
      !addresses().includes(ip) ||
      !root ||
      !path.isAbsolute(root) ||
      !fs.statSync(root).isDirectory() ||
      path.parse(root).root === root ||
      fs.lstatSync(root).isSymbolicLink()
    )
      throw Error("请从表情口袋中选择独立图库，再打开手机互连");
    session = await start(root, ip);
    return { address: session.address, code: session.code };
  });
  await win.loadFile(path.join(__dirname, "index.html"));
});
app.on("window-all-closed", () => {
  session?.close();
  app.quit();
});
