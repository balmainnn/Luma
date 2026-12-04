const portEl = document.getElementById("port");
const tokenEl = document.getElementById("token");
const statusEl = document.getElementById("status");
const saveBtn = document.getElementById("save");

chrome.storage.local.get(["lumaPort", "lumaToken"], (data) => {
  if (data.lumaPort) portEl.value = data.lumaPort;
  if (data.lumaToken) tokenEl.value = data.lumaToken;
});

chrome.runtime.sendMessage({ kind: "luma_status" }, (res) => {
  statusEl.textContent = res?.connected ? "Connected to Luma" : "Disconnected";
});

saveBtn.addEventListener("click", async () => {
  await chrome.storage.local.set({
    lumaPort: Number(portEl.value),
    lumaToken: tokenEl.value.trim(),
  });
  chrome.runtime.sendMessage({ kind: "luma_reconnect" }, () => {
    statusEl.textContent = "Reconnecting...";
    setTimeout(() => {
      chrome.runtime.sendMessage({ kind: "luma_status" }, (res) => {
        statusEl.textContent = res?.connected ? "Connected to Luma" : "Waiting for Luma...";
      });
    }, 800);
  });
});
