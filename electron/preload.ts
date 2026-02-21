import { contextBridge, ipcRenderer } from 'electron';

contextBridge.exposeInMainWorld('electron', {
    selectFolder: () => ipcRenderer.invoke('dialog:openDirectory'),
    saveFile: (filePath: string, content: string) => ipcRenderer.invoke('fs:writeFile', filePath, content),
});
