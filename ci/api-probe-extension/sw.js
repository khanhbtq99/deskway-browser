// Chạy một lần sau khi Deskway mở: thử từng API, gửi kết quả về máy chủ thử ở 127.0.0.1:8781.
const R = {};
const rep = async () => { try { await fetch("http://127.0.0.1:8781/report", { method: "POST", body: JSON.stringify(R) }); } catch (e) {} };
const step = async (name, fn) => { try { R[name] = await fn(); } catch (e) { R[name] = "LỖI: " + (e && e.message || e); } };
async function run() {
  await new Promise(r => setTimeout(r, 15000));
  await step("tabs.query", async () => (await chrome.tabs.query({})).map(t => ({ id: t.id, url: t.url, active: t.active, win: t.windowId })));
  await step("tabs.query.active", async () => (await chrome.tabs.query({ active: true, lastFocusedWindow: true })).map(t => t.url));
  await step("windows.getAll", async () => (await chrome.windows.getAll()).map(w => ({ id: w.id, type: w.type, focused: w.focused })));
  let created;
  await step("tabs.create", async () => { created = await chrome.tabs.create({ url: "http://127.0.0.1:8781/page.html?tao" }); return { id: created.id, url: created.pendingUrl || created.url }; });
  await new Promise(r => setTimeout(r, 4000));
  await step("tabs.query.after_create", async () => (await chrome.tabs.query({})).map(t => t.url));
  await step("tabs.update", async () => { const t = await chrome.tabs.update(created.id, { url: "http://127.0.0.1:8781/page.html?doi" }); return t && (t.pendingUrl || t.url); });
  await new Promise(r => setTimeout(r, 4000));
  await step("scripting.executeScript", async () => { const r = await chrome.scripting.executeScript({ target: { tabId: created.id }, func: () => document.title + " | " + location.href }); return r.map(x => x.result); });
  await step("debugger", async () => {
    const t = { tabId: created.id };
    await chrome.debugger.attach(t, "1.3");
    const v = await chrome.debugger.sendCommand(t, "Runtime.evaluate", { expression: "document.title", returnByValue: true });
    await chrome.debugger.detach(t);
    return v && v.result && v.result.value;
  });
  await step("sidePanel", async () => { if (!chrome.sidePanel) return "không có chrome.sidePanel"; await chrome.sidePanel.setOptions({ path: "panel.html", enabled: true }); return "setOptions được"; });
  await step("tabs.remove", async () => { await chrome.tabs.remove(created.id); return "được"; });
  await rep();
}
run();
