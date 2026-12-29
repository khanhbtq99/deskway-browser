// Bộ dịch chỉ tồn tại trong worker của giao diện tin cậy. Không có đường gửi chữ qua mạng.
"use strict";
let assets, legs, index = 0, packed, offset = 0, bergamot, service;
const models = [], pieces = [];
// Dữ liệu wasm và các mô hình đều được Rust cung cấp; không có tải ngầm.
self.fetch = () => Promise.reject(new Error("Offline translation worker"));
const need = () => postMessage({ type: "need", asset: index, offset });
const fail = (asset = null) => postMessage({ type: "error", asset });

async function unpack(file, bytes) {
  // Giới hạn dữ liệu giải nén đúng kích thước và băm do Mozilla công bố.
  const result = new Uint8Array(file.rawSize);
  const reader = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("gzip")).getReader();
  let written = 0;
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      if (written + value.length > result.length) throw Error("size");
      result.set(value, written);
      written += value.length;
    }
  } catch (e) {
    await reader.cancel().catch(() => {});
    throw e;
  }
  if (written !== result.length) throw Error("size");
  const digest = [...new Uint8Array(await crypto.subtle.digest("SHA-256", result))].map(b => b.toString(16).padStart(2, "0")).join("");
  if (digest !== file.hash) throw Error("hash");
  return result;
}

async function initEngine(bytes) {
  // Cấu hình tương thích Bergamot v4 của Firefox, GEMM fallback trong Chromium.
  bergamot = await new Promise((resolve, reject) => {
    let module;
    module = loadBergamot({
      wasmBinary: bytes.buffer, INITIAL_MEMORY: 41_943_040,
      print() {}, printErr() {}, onAbort: reject,
      onRuntimeInitialized: () => queueMicrotask(() => resolve(module)),
    });
  });
}

function modelFor(leg, files) {
  const vocab = new bergamot.AlignedMemoryList();
  if (files.vocab) vocab.push_back(files.vocab);
  else { vocab.push_back(files.srcvocab); vocab.push_back(files.trgvocab); }
  // Các tuỳ chọn Marian theo Firefox; không bật chất lượng, cache hay luồng phụ.
  const config = `\nbeam-size: 1\nnormalize: 1.0\nword-penalty: 0\nmax-length-break: 128\nmini-batch-words: 1024\nworkspace: 128\nmax-length-factor: 2.0\nskip-cost: true\ncpu-threads: 0\nquiet: true\nquiet-translation: true\ngemm-precision: ${leg.precision}\nalignment: soft\n`;
  return new bergamot.TranslationModel(leg.source, leg.target, config, files.model, files.lex || null, vocab, null);
}

async function acceptAsset(file, bytes) {
  const raw = await unpack(file, bytes);
  if (file.kind === "wasm") {
    await initEngine(raw);
    return;
  }
  const aligned = new bergamot.AlignedMemory(raw.byteLength, file.kind === "model" ? 256 : 64);
  aligned.getByteArrayView().set(raw);
  const leg = file.leg;
  (pieces[leg] ||= {})[file.kind] = aligned;
  if (assets[index + 1]?.leg !== leg) models.push(modelFor(legs[leg], pieces[leg]));
}

function translate(texts) {
  let messages, options, responses;
  try {
    messages = new bergamot.VectorString();
    options = new bergamot.VectorResponseOptions();
    for (const text of texts) {
      messages.push_back(text);
      options.push_back({ qualityScores: false, alignment: false, html: false });
    }
    responses = models.length === 1 ? service.translate(models[0], messages, options)
      : service.translateViaPivoting(models[0], models[1], messages, options);
    if (responses.size() !== texts.length) throw Error("response count");
    return texts.map((_, i) => responses.get(i).getTranslatedText());
  } finally {
    responses?.delete(); options?.delete(); messages?.delete();
  }
}

self.onmessage = async ({ data: m }) => {
  try {
    if (m.type === "init" && !assets) {
      assets = m.assets; legs = m.legs;
      packed = new Uint8Array(assets[0].size); need();
    } else if (m.type === "chunk" && packed && m.asset === index && m.offset === offset) {
      const bytes = new Uint8Array(m.bytes);
      if (!bytes.length || offset + bytes.length > packed.length) throw Error("chunk");
      packed.set(bytes, offset); offset += bytes.length;
      if (offset < packed.length) { need(); return; }
      const file = assets[index], contents = packed; packed = null;
      try { await acceptAsset(file, contents); }
      catch (_) { fail(index); return; }
      index++; offset = 0;
      if (index < assets.length) { packed = new Uint8Array(assets[index].size); need(); }
      else {
        service = new bergamot.BlockingService({ cacheSize: 0 });
        postMessage({ type: "ready", heap: bergamot.HEAPU8?.buffer.byteLength || 0 });
      }
    } else if (m.type === "batch" && service) {
      postMessage({ type: "result", batch: m.batch, texts: translate(m.texts), heap: bergamot.HEAPU8?.buffer.byteLength || 0 });
    } else throw Error("protocol");
  } catch (_) { fail(); }
};
