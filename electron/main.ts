import { app, BrowserWindow, shell, ipcMain, dialog } from 'electron';
import path from 'path';
import isDev from 'electron-is-dev';
import fs from 'fs';

function createWindow() {
    // Create the browser window.
    const mainWindow = new BrowserWindow({
        width: 1200,
        height: 800,
        minWidth: 1000,
        minHeight: 600,
        webPreferences: {
            preload: path.join(__dirname, 'preload.js'),
            nodeIntegration: false,
            contextIsolation: true,
            partition: 'persist:consortium',
        },
        titleBarStyle: 'hiddenInset', // Native Mac look
        trafficLightPosition: { x: 20, y: 20 }, // Adjust traffic lights
        backgroundColor: '#111827', // Match bg-gray-900
    });

    // Set Dock Icon on macOS
    if (process.platform === 'darwin') {
        const iconPath = isDev
            ? path.join(__dirname, '../public/icon.icns')
            : path.join(__dirname, '../dist/icon.icns');
        try {
            app.dock?.setIcon(iconPath);
        } catch (e) {
            console.warn('Failed to set dock icon (likely due to .icns format in dev mode):', e);
        }
    }

    // Load the index.html of the app.
    if (isDev) {
        mainWindow.loadURL('http://localhost:5173');
        // Open the DevTools.
        // mainWindow.webContents.openDevTools();
    } else {
        mainWindow.loadFile(path.join(__dirname, '../dist/index.html'));
    }

    // Open urls in the user's browser
    mainWindow.webContents.setWindowOpenHandler((edata) => {
        shell.openExternal(edata.url);
        return { action: 'deny' };
    });
}

// This method will be called when Electron has finished
// initialization and is ready to create browser windows.
// Some APIs can only be used after this event occurs.
app.whenReady().then(() => {
    createWindow();

    // IPC Handlers for Code Canvas Mode
    ipcMain.handle('dialog:openDirectory', async () => {
        const result = await dialog.showOpenDialog({
            properties: ['openDirectory'],
            title: 'Select Destination Folder'
        });
        if (result.canceled) {
            return null;
        } else {
            return result.filePaths[0]; // Return the selected directory path
        }
    });

    ipcMain.handle('fs:writeFile', async (_, filePath: string, content: string) => {
        try {
            // Ensure the directory exists just in case
            const dir = path.dirname(filePath);
            await fs.promises.mkdir(dir, { recursive: true });
            await fs.promises.writeFile(filePath, content, 'utf8');
            return { success: true };
        } catch (error) {
            console.error('Failed to write file:', error);
            if (error instanceof Error) {
                return { success: false, error: error.message };
            }
            return { success: false, error: 'Unknown error occurred while saving file.' };
        }
    });

    app.on('activate', function () {
        // On macOS it's common to re-create a window in the app when the
        // dock icon is clicked and there are no other windows open.
        if (BrowserWindow.getAllWindows().length === 0) createWindow();
    });
});

// Quit when all windows are closed, except on macOS. There, it's common
// for applications and their menu bar to stay active until the user quits
// explicitly with Cmd + Q.
app.on('window-all-closed', function () {
    if (process.platform !== 'darwin') app.quit();
});
