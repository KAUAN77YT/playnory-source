const {
  app,
  BrowserWindow,
  desktopCapturer,
  session
} = require('electron');
const path = require('node:path');

let mainWindow = null;

const LOCAL_URL = 'http://localhost:5173/';
const DIST_INDEX = path.join(__dirname, '../dist/index.html');

// Modos disponíveis:
// - 'auto': usa o servidor local se estiver ativo; caso contrário, abre o build local.
// - 'local': abre http://localhost:5173/ (use com o Vite em execução).
// - 'dist': abre o build local em dist/index.html.
// No aplicativo instalado, o build local é sempre utilizado.
const MODE = 'auto';

function getAllowedOrigins() {
  return [new URL(LOCAL_URL).origin];
}

async function isLocalServerRunning(url) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 1200);

  try {
    const response = await fetch(url, { signal: controller.signal });
    return response.ok || response.status < 500;
  } catch {
    return false;
  } finally {
    clearTimeout(timeout);
  }
}

async function loadUnifiedTarget(window) {
  if (MODE === 'local') {
    await window.loadURL(LOCAL_URL);
    return;
  }

  // A versão instalada nunca depende do Lovable nem de um site externo.
  if (MODE === 'dist' || app.isPackaged) {
    await window.loadFile(DIST_INDEX);
    return;
  }

  const localServerIsRunning = await isLocalServerRunning(LOCAL_URL);

  if (localServerIsRunning) {
    await window.loadURL(LOCAL_URL);
  } else {
    await window.loadFile(DIST_INDEX);
  }
}

function createWindow() {
  mainWindow = new BrowserWindow({
    width: 1280,
    height: 800,
    minWidth: 900,
    minHeight: 600,
    title: 'Plataforma Gamer',
    autoHideMenuBar: true,
    backgroundColor: '#111318',
    webPreferences: {
      nodeIntegration: false,
      contextIsolation: true
    }
  });

  void loadUnifiedTarget(mainWindow).catch((error) => {
    console.error('Não foi possível abrir a Plataforma Gamer:', error);
  });

  // Impede que novas janelas sejam abertas pelo conteúdo do aplicativo.
  mainWindow.webContents.setWindowOpenHandler(() => ({
    action: 'deny'
  }));

  // Permite apenas navegação local. O conteúdo da aplicação pode continuar
  // fazendo chamadas normais ao Supabase e ao LiveKit pela rede.
  mainWindow.webContents.on('will-navigate', (event, url) => {
    if (url.startsWith('file://')) {
return;
    }

    try {
      const origin = new URL(url).origin;
      if (!getAllowedOrigins().includes(origin)) {
        event.preventDefault();
      }
    } catch {
      event.preventDefault();
    }
  });

  mainWindow.on('closed', () => {
    mainWindow = null;
  });
}

app.whenReady().then(() => {
  // Permite que o navegador do Electron escolha a tela ou janela
  // que será compartilhada pela API getDisplayMedia do LiveKit.
  session.defaultSession.setDisplayMediaRequestHandler(
    (_request, callback) => {
      desktopCapturer
        .getSources({ types: ['screen', 'window'] })
        .then((sources) => {
          if (sources.length > 0) {
            callback({
              video: sources[0],
              audio: 'loopback'
            });
          } else {
            callback({});
          }
        })
        .catch((error) => {
          console.error('Não foi possível obter as fontes de captura:', error);
          callback({});
        });
    }
  );

  createWindow();

  app.on('activate', () => {
    if (BrowserWindow.getAllWindows().length === 0) {
      createWindow();
    }
  });
}).catch((error) => {
  console.error('Erro ao iniciar a Plataforma Gamer:', error);
});

app.on('window-all-closed', () => {
  if (process.platform !== 'darwin') {
    app.quit();
  }
});
