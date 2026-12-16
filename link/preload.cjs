const { contextBridge, ipcRenderer } = require("electron");
contextBridge.exposeInMainWorld("pocket", {
  options: () => ipcRenderer.invoke("options"),
  pair: (ip) => ipcRenderer.invoke("pair", ip),
});
