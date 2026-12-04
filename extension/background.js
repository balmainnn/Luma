let ws = null;
let reconnectDelay = 1500;
let reconnectTimer = null;

async function getConfig() {
  const data = await chrome.storage.local.get(["lumaPort", "lumaToken"]);
  return {
    port: Number(data.lumaPort) || 0,
    token: String(data.lumaToken || ""),
  };
}

async function connect() {
  if (reconnectTimer) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }
  const { port, token } = await getConfig();
  if (!port || !token) {
    return;
  }

  try {
    ws = new WebSocket(`ws://127.0.0.1:${port}`);
  } catch {
    scheduleReconnect();
    return;
  }

  ws.onopen = () => {
    reconnectDelay = 1500;
    ws.send(JSON.stringify({ type: "hello", token }));
  };

  ws.onmessage = async (event) => {
    try {
      const cmd = JSON.parse(event.data);
      const tabs = await chrome.tabs.query({ url: "https://music.youtube.com/*" });
      for (const tab of tabs) {
        if (tab.id) {
          chrome.tabs.sendMessage(tab.id, { kind: "luma_command", payload: cmd }).catch(() => {});
        }
      }
    } catch {
      // ignore malformed messages
    }
  };

  ws.onclose = () => {
    ws = null;
    scheduleReconnect();
  };

  ws.onerror = () => {
    ws?.close();
  };
}

function scheduleReconnect() {
  if (reconnectTimer) return;
  reconnectTimer = setTimeout(() => {
    reconnectDelay = Math.min(reconnectDelay * 1.5, 15000);
    connect();
  }, reconnectDelay);
}

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (msg?.kind === "luma_now_playing" && ws && ws.readyState === WebSocket.OPEN) {
    ws.send(JSON.stringify(msg.payload));
  } else if (msg?.kind === "luma_reconnect") {
    ws?.close();
    connect();
    sendResponse({ ok: true });
  } else if (msg?.kind === "luma_status") {
    sendResponse({ connected: Boolean(ws && ws.readyState === WebSocket.OPEN) });
  }
});

connect();
