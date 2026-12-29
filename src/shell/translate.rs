//! Dịch nội bộ: một phiên/worker đang hoạt động, mô hình ghim từ Mozilla.
//! Chữ trang chỉ đi qua IPC của Deskway, không nằm trong yêu cầu mạng hay file.
use super::*;
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

mod host;

const WASM: &[u8] = include_bytes!("../../assets/translate/bergamot.wasm.gz");
const GLUE: &str = include_str!("../../assets/translate/bergamot-translator.js");
const WORKER: &str = include_str!("../../assets/translate/worker.js");
const CATALOG: &str = include_str!("../../assets/translate/catalog.json");
const BASE: &str = "https://storage.googleapis.com/moz-fx-translations-data--303e-prod-translations-data/";
const CHUNK: usize = 256 * 1024;
const MAX_BATCH: usize = 8;
const MAX_TEXT_BYTES: usize = 24 * 1024;
const MAX_RESULT_BYTES: usize = 48 * 1024;
const MAX_FILE: usize = 100 * 1024 * 1024;
static CACHE: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
struct Asset {
    kind: String,
    name: String,
    #[serde(default, skip_serializing)]
    path: String,
    raw_size: usize,
    hash: String,
    size: usize,
    #[serde(default)]
    leg: Option<usize>,
}
#[derive(Clone, Deserialize)]
struct Pack { source: String, target: String, files: Vec<Asset> }
#[derive(Deserialize)]
struct Catalogue { packs: std::collections::BTreeMap<String, Pack> }
#[derive(Clone, Serialize)]
struct Leg { source: String, target: String, precision: &'static str }
#[derive(Clone)]
struct Plan { assets: Vec<Asset>, legs: Vec<Leg> }

fn language(s: &str) -> String {
    let s = s.trim().to_ascii_lowercase().replace('_', "-");
    if s == "zh" || s.starts_with("zh-") {
        if s.contains("hant") || s.ends_with("-tw") || s.ends_with("-hk") || s.ends_with("-mo") {
            return "zh-hant".into();
        }
        return "zh-hans".into();
    }
    match s.split('-').next().unwrap_or("") {
        "no" | "nn" => "nb".into(), "fil" => "tl".into(), "iw" => "he".into(),
        "" => "en".into(), x => x.into(),
    }
}
fn plan(lang: &str) -> Option<Plan> {
    static PACKS: OnceLock<Option<Catalogue>> = OnceLock::new();
    let catalog = PACKS.get_or_init(|| serde_json::from_str(CATALOG).ok()).as_ref()?;
    let lang = language(lang);
    if lang == "vi" { return None; }
    let pairs = if lang == "en" { vec!["en-vi".to_string()] } else { vec![format!("{lang}-en"), "en-vi".into()] };
    let mut assets = vec![Asset {
        kind: "wasm".into(), name: "bergamot-translator.wasm".into(), path: String::new(),
        raw_size: 4_960_506, hash: "f38ef807636a7c994afedaab7ff8ffe0d590d21897f05139f747b80fd7bbe926".into(),
        size: WASM.len(), leg: None,
    }];
    let mut legs = Vec::new();
    for pair in pairs {
        let pack = catalog.packs.get(&pair)?;
        let precision = if pack.files.iter().any(|f| f.kind == "model" && f.name.ends_with("intgemm8.bin")) {
            "int8shiftAll"
        } else { "int8shiftAlphaAll" };
        for mut file in pack.files.iter().cloned() {
            if file.size == 0 || file.size > MAX_FILE || file.raw_size == 0 || file.raw_size > MAX_FILE
                || file.hash.len() != 64 || !file.hash.bytes().all(|b| b.is_ascii_hexdigit())
                || !file.path.starts_with("models/") || file.path.contains("..") || file.path.contains(['?', '#', '\\'])
            { return None; }
            file.leg = Some(legs.len());
            assets.push(file);
        }
        legs.push(Leg { source: pack.source.clone(), target: pack.target.clone(), precision });
    }
    Some(Plan { assets, legs })
}
fn cache_dir() -> PathBuf { profile().join("translation-models") }
fn cache_path(file: &Asset) -> PathBuf { cache_dir().join(format!("{}-{}.gz", file.hash, file.size)) }
fn cached(file: &Asset) -> bool {
    file.leg.is_none() || std::fs::symlink_metadata(cache_path(file)).is_ok_and(|m| m.is_file() && m.len() == file.size as u64)
}
fn missing_size(plan: &Plan) -> usize { plan.assets.iter().filter(|f| !cached(f)).map(|f| f.size).sum() }

fn download(plan: &Plan, token: &str, cancel: &AtomicBool) -> Result<(), ()> {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    // Xoá kho chờ lượt tải đã huỷ dừng hẳn, không để file vừa xoá lại được tạo.
    let _lock = CACHE.lock().map_err(|_| ())?;
    std::fs::create_dir_all(cache_dir()).map_err(|_| ())?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build())
        .timeout_global(Some(Duration::from_secs(180)))
        .max_redirects(0).build().into();
    for file in &plan.assets {
        if cancel.load(Ordering::Relaxed) { return Err(()); }
        if cached(file) { continue; }
        let dest = cache_path(file);
        let tmp = dest.with_extension(format!("{token}.part"));
        let result = (|| {
            // URL chỉ từ bảng tĩnh, không có chữ trang, cookie hay Referer.
            let url = format!("{BASE}{}", file.path);
            let res = agent.get(&url).header("Accept-Encoding", "identity").call().map_err(|_| ())?;
            let mut reader = res.into_body().into_reader();
            let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|_| ())?;
            let mut n = 0;
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                if cancel.load(Ordering::Relaxed) { return Err(()); }
                let got = reader.read(&mut buf).map_err(|_| ())?;
                if got == 0 { break; }
                n += got;
                if n > file.size { return Err(()); }
                output.write_all(&buf[..got]).map_err(|_| ())?;
            }
            drop(output);
            if n != file.size || cancel.load(Ordering::Relaxed) { return Err(()); }
            if dest.exists() { std::fs::remove_file(&dest).map_err(|_| ())?; }
            std::fs::rename(&tmp, &dest).map_err(|_| ())
        })();
        if result.is_err() { let _ = std::fs::remove_file(tmp); return Err(()); }
        // Worker kiểm kích thước và SHA-256 sau giải nén trước khi đưa vào WASM.
    }
    Ok(())
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(crate) enum PageEvent {
    Ready { token: String, lang: String },
    Batch { token: String, batch: u32, texts: Vec<String> },
    Idle { token: String },
    Cancel { token: String },
}
impl PageEvent {
    fn token(&self) -> &str {
        match self { Self::Ready { token, .. } | Self::Batch { token, .. } | Self::Idle { token } | Self::Cancel { token } => token }
    }
    pub(crate) fn parse(payload: &str) -> Option<Self> {
        if payload.len() > 48 * 1024 { return None; }
        let e: Self = serde_json::from_str(payload).ok()?;
        if e.token().len() != 32 || !e.token().bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
        match &e {
            Self::Ready { lang, .. } if lang.len() > 40 => None,
            Self::Batch { texts, .. } if texts.is_empty() || texts.len() > MAX_BATCH
                || texts.iter().any(|t| t.trim().is_empty()) || texts.iter().map(String::len).sum::<usize>() > MAX_TEXT_BYTES => None,
            _ => Some(e),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase { Language, Consent, Download, Ready, Loading, Translating }
struct Batch { id: u32, texts: Vec<String> }
struct Job {
    token: String, page: i32, frame: String, sidebar: i32, phase: Phase,
    consent_bytes: usize,
    plan: Option<Plan>, pending: Option<Batch>, loaded: bool, asset: usize, offset: usize,
    last_batch: u32, cancel: Arc<AtomicBool>, progress: Instant, watching: bool,
}
#[derive(Default)]
pub(super) struct TranslationState {
    job: Option<Job>,
    clearing: bool,
    shutting_down: bool,
    host: Option<host::Host>,
    next_host: u64,
}
pub(crate) const CONTROL: &str = "dw-translation-control";

/// Không cho trang này vào danh sách is_ui_page: không có cầu lệnh của thanh bên.
pub(crate) fn is_host_url(url: &str, sidebar: &str) -> bool {
    sidebar.strip_suffix("sidebar.html").filter(|p| p.starts_with("file:"))
        .is_some_and(|base| url == format!("{base}translate-host.html"))
}

fn control(frame: &cef::Frame, data: serde_json::Value) {
    if let Some(mut msg) = cef::process_message_create(Some(&cs(CONTROL))) {
        if let Some(args) = msg.argument_list() { args.set_string(0, Some(&cs(&data.to_string()))); }
        frame.send_process_message(cef::ProcessId::RENDERER, Some(&mut msg));
    }
}

impl Shell {
    fn translation_page(&self, j: &Job) -> Option<cef::Frame> {
        self.browser_by_id(j.page).and_then(|b| b.main_frame()).filter(|f| crate::tasks::s(&f.identifier()) == j.frame)
    }
    fn translation_host_call(&self, j: &Job, method: &str, args: serde_json::Value) -> bool {
        let Some(f) = self.translation.host.as_ref()
            .filter(|h| h.token == j.token && !h.closing && h.started)
            .and_then(|h| h.browser.as_ref()).and_then(|b| b.main_frame())
            .filter(|f| is_host_url(&crate::tasks::s(&f.url()), &ui_url())) else { return false };
        let Some(a) = args.as_array() else { return false };
        let args = a.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
        f.execute_java_script(Some(&cs(&format!("window.__dwTranslate&&__dwTranslate.{method}({args})"))), Some(&cs("deskway://translate-host")), 0);
        true
    }
    fn translation_status(&self, j: &Job, text: &str) {
        if let Some(f) = self.translation_page(j) {
            control(&f, serde_json::json!({"op":"status","token":j.token,"text":text}));
        }
    }
    fn translation_stop(&mut self, restore: bool, message: &str) {
        let job = self.translation.job.take();
        if let Some(j) = &job { j.cancel.store(true, Ordering::Relaxed); }
        self.translation_close_host();
        if let Some(j) = job {
            if j.phase == Phase::Consent { self.schedule_push(); }
            if let Some(f) = self.translation_page(&j) {
                control(&f, if restore { serde_json::json!({"op":"restore"}) }
                    else { serde_json::json!({"op":"stop","token":j.token,"text":message}) });
            }
        }
    }
    pub(crate) fn translation_browser_gone(&mut self, id: i32) {
        if self.translation.job.as_ref().is_some_and(|j| j.page == id || j.sidebar == id) {
            self.translation_stop(false, tr("Đã dừng dịch"));
        }
    }

    /// Menu native là đường duy nhất bắt đầu phiên/tải. Trang chỉ gửi lô chữ cho
    /// phiên đã mở và đúng khung chính.
    pub(super) fn translate_start(&mut self, browser: i32, selection: Option<String>, x: i32, y: i32) {
        if self.translation.clearing || self.translation.shutting_down { return; }
        let Some(frame) = self.browser_by_id(browser).and_then(|b| b.main_frame()) else { return };
        let url = crate::tasks::s(&frame.url());
        if !(url.starts_with("http://") || url.starts_with("https://")) { return; }
        let Some(sidebar) = self.sidebar.as_ref().and_then(|v| v.browser()).map(|b| b.identifier()) else { return };
        use rand_core::RngCore;
        let mut nonce = [0u8; 16];
        if rand_core::OsRng.try_fill_bytes(&mut nonce).is_err() { return; }
        let token: String = nonce.iter().map(|b| format!("{b:02x}")).collect();
        let mode = if selection.is_some() { "selection" } else { "page" };
        let text = selection.unwrap_or_default();
        if text.len() > 64 * 1024 || text.chars().count() > 16_000 {
            self.ui_call(&format!("__dw.toast({})", serde_json::to_string(tr("Đoạn chọn quá dài, hãy chọn ngắn hơn")).unwrap_or_default()));
            return;
        }
        self.translation_stop(false, tr("Đã dừng dịch"));
        self.translation.job = Some(Job {
            token: token.clone(), page: browser, sidebar, frame: crate::tasks::s(&frame.identifier()),
            phase: Phase::Language, consent_bytes: 0, plan: None, pending: None, loaded: false, asset: 0, offset: 0, last_batch: 0,
            cancel: Arc::new(AtomicBool::new(false)), progress: Instant::now(), watching: false,
        });
        control(&frame, serde_json::json!({
            "op":"start","token":token,"mode":mode,"text":text,"x":x,"y":y,
            "labels": {
                "title":tr("Dịch trên máy"),"close":tr("Đóng"),"original":tr("Hiện bản gốc"),
                "preparing":tr("Đang chuẩn bị bản dịch…"),"translating":tr("Đang dịch…"),
                "done":tr("Đã dịch sang tiếng Việt"),"failed":tr("Không dịch được. Hãy thử lại.")
            }
        }));
        self.translation_touch();
    }

    pub(crate) fn translation_event(&mut self, browser: i32, event: PageEvent) {
        let Some(j) = &self.translation.job else { return };
        if j.page != browser || j.token != event.token() || self.translation_page(j).is_none() { return; }
        match event {
            PageEvent::Ready { lang, .. } if j.phase == Phase::Language => {
                let Some(p) = plan(&lang) else {
                    self.translation_stop(false, if language(&lang) == "vi" { tr("Trang đã là tiếng Việt") } else { tr("Chưa có mô hình cho ngôn ngữ này") });
                    return;
                };
                let bytes = missing_size(&p);
                let Some(j) = self.translation.job.as_mut() else { return };
                j.plan = Some(p);
                if bytes == 0 { self.translation_begin_page(); }
                else {
                    j.phase = Phase::Consent;
                    j.consent_bytes = bytes;
                    self.schedule_push();
                    self.translation_touch();
                }
            }
            PageEvent::Batch { batch, texts, .. } if j.phase == Phase::Ready && j.pending.is_none() && batch > j.last_batch => {
                let Some(j) = self.translation.job.as_mut() else { return };
                j.last_batch = batch;
                j.pending = Some(Batch { id: batch, texts });
                if j.loaded { self.translation_send_batch(); } else { self.translation_load_worker(); }
            }
            PageEvent::Idle { .. } if j.phase == Phase::Ready && j.pending.is_none() => {
                if let Some(j) = self.translation.job.as_mut() { j.loaded = false; }
                self.translation_close_host();
            }
            PageEvent::Cancel { .. } => self.translation_stop(true, ""),
            _ => {}
        }
    }

    fn translation_begin_page(&mut self) {
        let Some(j) = self.translation.job.as_mut() else { return };
        j.phase = Phase::Ready;
        if let Some(j) = &self.translation.job {
            if let Some(f) = self.translation_page(j) { control(&f, serde_json::json!({"op":"begin","token":j.token})); }
        }
    }
    /// Thẻ dùng cơ chế hỏi sẵn của Deskway, chỉ ở đúng thanh bên và tab đang hiện.
    /// Chỉ cho bài thử: việc dịch đang ở bước nào, trình duyệt ẩn của bộ dịch còn mở không.
    pub(super) fn translation_probe(&self) -> serde_json::Value {
        serde_json::json!({
            "phase": self.translation.job.as_ref().map(|j| format!("{:?}", j.phase)),
            "host": self.translation.host.is_some(),
        })
    }

    pub(super) fn translation_consent_card(&self, front: &[TabId]) -> Option<serde_json::Value> {
        let j = self.translation.job.as_ref().filter(|j| j.phase == Phase::Consent)?;
        if self.sidebar.as_ref()?.browser()?.identifier() != j.sidebar
            || !front.contains(&self.tab_of(j.page)?) || self.translation_page(j).is_none() { return None; }
        let mb = format!("{:.1}", j.consent_bytes as f64 / 1_000_000.0);
        let text = trf("Tải mô hình dịch từ kho Mozilla ({mb} MB)? Chữ trên trang chỉ được dịch trên máy.", &[("mb", &mb)]);
        Some(serde_json::json!({"kind":"translate", "token":j.token, "text":text}))
    }

    pub(super) fn translation_consent_from(&mut self, browser: i32, token: String, allow: bool) {
        let Some(j) = self.translation.job.as_ref() else { return };
        if j.sidebar != browser || j.token != token || j.phase != Phase::Consent
            || self.translation_page(j).is_none() { return; }
        self.translation_consent(allow);
    }

    fn translation_consent(&mut self, allow: bool) {
        if !allow { self.translation_stop(true, ""); return; }
        let Some(j) = self.translation.job.as_mut() else { return };
        let Some(plan) = j.plan.clone() else { return };
        j.phase = Phase::Download;
        let token = j.token.clone();
        let cancel = j.cancel.clone();
        self.schedule_push();
        if let Some(j) = &self.translation.job { self.translation_status(j, tr("Đang tải mô hình dịch…")); }
        std::thread::spawn(move || {
            let ok = download(&plan, &token, &cancel).is_ok();
            defer(move |sh| {
                if !sh.translation.job.as_ref().is_some_and(|j| j.token == token && j.phase == Phase::Download) { return; }
                if ok { sh.translation_begin_page(); }
                else { sh.translation_stop(false, tr("Không tải được mô hình dịch. Hãy thử lại.")); }
            });
        });
        self.translation_touch();
    }
    fn translation_load_worker(&mut self) {
        let Some(j) = self.translation.job.as_mut() else { return };
        let Some(p) = &j.plan else { return };
        if missing_size(p) != 0 { self.translation_stop(false, tr("Mô hình dịch đã bị xoá. Hãy dịch lại.")); return; }
        j.phase = Phase::Loading; j.asset = 0; j.offset = 0;
        self.translation_open_host();
        self.translation_touch();
    }
    fn translation_send_batch(&mut self) {
        let Some(j) = self.translation.job.as_mut() else { return };
        j.phase = Phase::Translating;
        let Some(j) = &self.translation.job else { return };
        let Some(batch) = &j.pending else { return };
        if !self.translation_host_call(j, "batch", serde_json::json!([j.token, batch.id, batch.texts])) {
            self.translation_stop(false, tr("Không dịch được. Hãy thử lại.")); return;
        }
        self.translation_touch();
    }
    fn translation_chunk(&mut self, asset: usize, offset: usize) {
        let Some(j) = self.translation.job.as_ref() else { return };
        if j.phase != Phase::Loading || j.asset != asset || j.offset != offset { return; }
        let Some(file) = j.plan.as_ref().and_then(|p| p.assets.get(asset)) else { return };
        if offset >= file.size { return; }
        let n = (file.size - offset).min(CHUNK);
        let mut bytes = vec![0u8; n];
        let result = if file.leg.is_none() {
            WASM.get(offset..offset+n).map(|b| bytes.copy_from_slice(b)).ok_or(())
        } else {
            std::fs::File::open(cache_path(file)).and_then(|mut f| { f.seek(SeekFrom::Start(offset as u64))?; f.read_exact(&mut bytes) }).map_err(|_| ())
        };
        if result.is_err() { self.translation_stop(false, tr("Không đọc được mô hình dịch. Hãy thử lại.")); return; }
        use base64::Engine;
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        let size = file.size;
        if !self.translation_host_call(j, "chunk", serde_json::json!([j.token, asset, offset, b64])) {
            self.translation_stop(false, tr("Không dịch được. Hãy thử lại.")); return;
        }
        if let Some(j) = self.translation.job.as_mut() {
            j.offset += n;
            if j.offset == size { j.offset = 0; j.asset += 1; }
        }
        self.translation_touch();
    }

    fn translation_host_command(&mut self, generation: u64, browser: i32, cmd: Command) {
        let Some(j) = self.translation.job.as_ref() else { return };
        if !self.translation.host.as_ref().is_some_and(|h| h.generation == generation
            && !h.closing && h.started && h.token == j.token
            && h.browser.as_ref().is_some_and(|b| b.identifier() == browser))
            || self.translation_page(j).is_none() { return; }
        match cmd {
            Command::TranslateChunk { token, asset, offset } if token == j.token => self.translation_chunk(asset, offset),
            Command::TranslateWorkerReady { token } if token == j.token && j.phase == Phase::Loading
                && j.plan.as_ref().is_some_and(|p| j.asset == p.assets.len()) => {
                if let Some(j) = self.translation.job.as_mut() { j.loaded = true; }
                self.translation_send_batch();
            }
            Command::TranslateResult { token, batch, texts } if token == j.token && j.phase == Phase::Translating => {
                if !j.pending.as_ref().is_some_and(|b| b.id == batch && b.texts.len() == texts.len())
                    || texts.iter().map(String::len).sum::<usize>() > MAX_RESULT_BYTES
                { self.translation_stop(false, tr("Không dịch được. Hãy thử lại.")); return; }
                if let Some(f) = self.translation_page(j) {
                    control(&f, serde_json::json!({"op":"result","token":j.token,"batch":batch,"texts":texts}));
                }
                if let Some(j) = self.translation.job.as_mut() { j.phase = Phase::Ready; j.pending = None; }
                self.translation_touch();
            }
            Command::TranslateError { token, asset } if token == j.token => {
                // Chỉ gỡ cache của file thuộc kế hoạch, không nhận đường dẫn từ JS.
                if let Some(f) = asset.and_then(|i| j.plan.as_ref()?.assets.get(i)).filter(|f| f.leg.is_some()) {
                    let _ = std::fs::remove_file(cache_path(f));
                }
                self.translation_stop(false, tr("Không dịch được. Hãy thử lại."));
            }
            _ => {}
        }
    }

    pub(super) fn translation_shutdown(&mut self) {
        self.translation.shutting_down = true;
        self.translation_stop(false, tr("Đã dừng dịch"));
        self.translation_close_host();
    }

    pub(super) fn translation_clear(&mut self) {
        if self.translation.clearing { return; }
        self.translation_stop(true, "");
        self.translation.clearing = true;
        std::thread::spawn(|| {
            let ok = CACHE.lock().is_ok_and(|_guard| {
                let dir = cache_dir();
                !dir.exists() || std::fs::remove_dir_all(dir).is_ok()
            });
            defer(move |sh| {
                sh.translation.clearing = false;
                let text = if ok { tr("Đã xoá mô hình dịch") } else { tr("Không xoá được mô hình dịch") };
                sh.ui_call(&format!("__dw.toast({})", serde_json::to_string(text).unwrap_or_default()));
            });
        });
    }

    // Một đồng hồ giám sát chỉ tồn tại khi có công việc. Ô đang chờ DOM
    // mới không giữ worker hoặc bộ hẹn giờ lặp.
    fn translation_touch(&mut self) {
        let Some(j) = self.translation.job.as_mut() else { return };
        j.progress = Instant::now();
        if j.watching { return; }
        j.watching = true;
        let token = j.token.clone();
        post_ui_delayed(30_000, move || defer(move |sh| sh.translation_watch(token)));
    }
    fn translation_watch(&mut self, token: String) {
        let Some(j) = self.translation.job.as_mut().filter(|j| j.token == token) else { return };
        j.watching = false;
        if j.phase == Phase::Ready && !j.loaded { return; }
        let limit = if j.phase == Phase::Consent { 600 } else if j.phase == Phase::Download { 400 } else { 120 };
        if j.progress.elapsed().as_secs() > limit {
            self.translation_stop(false, tr("Không dịch được. Hãy thử lại.")); return;
        }
        j.watching = true;
        post_ui_delayed(30_000, move || defer(move |sh| sh.translation_watch(token)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verified_catalog_has_direct_and_pivot() {
        let direct = plan("en-US").unwrap();
        assert_eq!(direct.legs.len(), 1);
        assert_eq!(direct.assets[0].kind, "wasm");
        assert_eq!(direct.assets.iter().skip(1).map(|f| f.size).sum::<usize>(), 26_890_915);
        for source in ["es", "ja", "ko", "zh-TW", "zh-CN", "fr", "ru"] {
            let route = plan(source).unwrap();
            assert_eq!(route.legs.len(), 2);
            assert_eq!(route.legs[0].target, "en");
            assert_eq!(route.legs[1].target, "vi");
        }
        assert!(plan("vi-VN").is_none());
        assert!(plan("../../").is_none());
    }
    #[test]
    fn page_messages_are_bounded() {
        let token = "0123456789abcdef0123456789abcdef";
        assert!(PageEvent::parse(&serde_json::json!({"op":"batch","token":token,"batch":1,"texts":["Hello"]}).to_string()).is_some());
        assert!(PageEvent::parse(&serde_json::json!({"op":"batch","token":token,"batch":1,"texts":["x".repeat(25000)]}).to_string()).is_none());
        assert!(PageEvent::parse(&serde_json::json!({"op":"batch","token":token,"batch":1,"texts":vec!["hi";9]}).to_string()).is_none());
        assert!(PageEvent::parse(r#"{"op":"ready","token":"fake","lang":"en"}"#).is_none());
    }
}
