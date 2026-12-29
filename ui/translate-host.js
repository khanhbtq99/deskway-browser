// Cầu nối chỉ trong thanh bên tin cậy. Worker và bộ nhớ WASM được huỷ khi hết một lượt dịch.
"use strict";
(() => {
  let current = null;
  const send = cmd => window.deskway?.send(JSON.stringify(cmd));
  function stop(token) {
    if (!current || (token && current.token !== token)) return;
    const old = current;
    current = null;
    old.worker.terminate();
  }
  function error(token, asset = null) {
    if (current?.token !== token) return;
    stop(token);
    send({ cmd: "translate_error", token, asset });
  }
  window.__dwTranslate = {
    consent(token, text) {
      send({ cmd: "translate_consent", token, allow: window.confirm(text) });
    },
    start(token, assets, legs, glue, workerCode) {
      stop();
      let url;
      try {
        // Chỉ hai chuỗi mã nhúng đã soát của Deskway/Mozilla, không có chữ của trang web.
        url = URL.createObjectURL(new Blob([glue, "\n", workerCode], { type: "text/javascript" }));
        const worker = new Worker(url);
        current = { token, worker };
        worker.onmessage = ({ data: m }) => {
          if (current?.worker !== worker) return;
          if (m.type === "need") send({ cmd: "translate_chunk", token, asset: m.asset, offset: m.offset });
          else if (m.type === "ready") send({ cmd: "translate_worker_ready", token });
          else if (m.type === "result") {
            const response = { cmd: "translate_result", token, batch: m.batch, texts: m.texts };
            if (new TextEncoder().encode(JSON.stringify(response)).length >= 60 * 1024) error(token);
            else send(response);
          }
          else if (m.type === "error") error(token, m.asset ?? null);
        };
        worker.onerror = () => error(token);
        worker.postMessage({ type: "init", assets, legs });
      } catch (_) {
        stop(token);
        send({ cmd: "translate_error", token, asset: null });
      } finally {
        if (url) URL.revokeObjectURL(url);
      }
    },
    chunk(token, asset, offset, base64) {
      if (current?.token !== token) return;
      try {
        const bytes = Uint8Array.from(atob(base64), c => c.charCodeAt(0));
        current.worker.postMessage({ type: "chunk", asset, offset, bytes: bytes.buffer }, [bytes.buffer]);
      } catch (_) { error(token, asset); }
    },
    batch(token, batch, texts) {
      if (current?.token === token) current.worker.postMessage({ type: "batch", batch, texts });
    },
    stop,
  };
  addEventListener("pagehide", () => stop());
})();
