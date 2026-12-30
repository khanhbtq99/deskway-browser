//! Nối phần cảnh báo (safety.rs) với CEF: chặn điều hướng tới trang xấu, giữ lại file tải về nguy hiểm.

use crate::safety::{self, Action, Risk, Why};
use crate::shell::defer;
use crate::tasks::{post_ui, post_ui_delayed, s};
use cef::*;
use std::collections::BTreeMap;
use std::sync::Mutex;

fn load(b: &Browser, url: String) {
    // Làm sau khi CEF xong lượt điều hướng đang bị huỷ.
    let b = b.clone();
    post_ui(move || {
        if let Some(f) = b.main_frame() {
            f.load_url(Some(&CefString::from(url.as_str())));
        }
    });
}

/// Gọi cho mọi lần điều hướng (kể cả chuyển hướng, khung con, xem nhanh, popup). Trả về true là huỷ lượt đó.
pub fn on_browse(b: &Browser, frame: &Frame, url: &str) -> bool {
    let main = frame.is_main() != 0;
    if main && url.contains("blocked.html?act=") {
        if let Some(a) = safety::action(url, &s(&frame.url())) {
            act(b, a);
            return true;
        }
    }
    let Some(why) = safety::block(url) else { return false };
    if !main {
        // Khung con (quảng cáo, trang nhúng) của trang xấu thì bỏ trống; tên nhái chỉ là phỏng đoán nên không chặn ngầm.
        return matches!(why, Why::List | Why::Vietnam | Why::Test);
    }
    if std::env::var_os("DESKWAY_SELFTEST").is_some() {
        eprintln!("[deskway-safety] chặn {url} ({why:?})");
    }
    let st = crate::settings_global();
    load(b, safety::page_url(url, &why, &st.theme, &st.look));
    true
}

fn act(b: &Browser, a: Action) {
    match a {
        Action::Back if b.can_go_back() != 0 => {
            let b = b.clone();
            post_ui(move || b.go_back());
        }
        // Không có trang trước: khung xem nhanh thì đóng, tab thì về trang tab mới.
        Action::Back => {
            let id = b.identifier();
            let tab = b.clone();
            // Không đóng khung xem nhanh ngay trong lúc nó đang xử lý lượt điều hướng này: libcef sẽ sập.
            post_ui_delayed(30, move || {
                defer(move |sh| {
                    if !sh.close_peek_of(id) {
                        load(&tab, crate::shell::newtab_url());
                    }
                })
            });
        }
        Action::Go(url) => {
            safety::allow_session(&url);
            load(b, url);
        }
        Action::Always(url) => {
            safety::allow_session(&url);
            if let Some(site) = safety::site_of(&url) {
                defer(move |sh| sh.safe_site(site));
            }
            load(b, url);
        }
        Action::Real(url) => load(b, url),
    }
}

// ---------------- File tải về ----------------

/// File đang chờ người dùng chọn giữ hay bỏ. Trong lúc chờ, Chromium để dữ liệu ở file tạm, chưa có tên thật.
struct Held {
    name: String,
    host: String,
    risk: Risk,
    cb: BeforeDownloadCallback,
    // Gắn bởi Shell sau callback CEF; chưa gắn thì chưa hiện trên thanh bên.
    owner: Option<(Option<crate::model::TabId>, u32)>,
}

static HELD: Mutex<BTreeMap<u32, Held>> = Mutex::new(BTreeMap::new());

fn held() -> std::sync::MutexGuard<'static, BTreeMap<u32, Held>> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Trả về true nếu giữ file lại để hỏi; false thì tải như thường.
pub fn hold_download(browser: Option<&mut Browser>, item: Option<&mut DownloadItem>, name: &str, cb: &BeforeDownloadCallback) -> bool {
    let Some(d) = item else { return false };
    let browser_id = browser.as_ref().map(|b| b.identifier());
    let page = browser.and_then(|b| b.main_frame()).map(|f| s(&f.url())).unwrap_or_default();
    let mut from = s(&d.url());
    if !from.starts_with("http") {
        // blob:, data: do trang tự tạo.
        from = page.clone();
    }
    let Some(risk) = safety::file_risk(name, &from, &page) else { return false };
    let host = Some(crate::model::host_of(&from)).filter(|h| !h.is_empty()).unwrap_or_else(|| crate::model::host_of(&page));
    let name: String = name.chars().filter(|c| !safety::is_hidden_char(*c)).collect();
    let id = d.id();
    held().insert(id, Held { name, host, risk, cb: cb.clone(), owner: None });
    defer(move |sh| sh.register_download_card(id, browser_id));
    true
}

/// Dòng trong danh sách tải xuống của file đang chờ: chưa có tên thật.
pub fn mark(d: &mut crate::shell::Download) {
    let mut h = held();
    let Some(x) = h.get(&d.id) else { return };
    match d.state.as_str() {
        "running" | "paused" | "done" => {
            d.name = x.name.clone();
            d.state = "held".into();
        }
        // Bị huỷ hay lỗi mạng trong lúc chờ: thẻ hỏi không còn ý nghĩa.
        _ => {
            h.remove(&d.id);
        }
    }
}

pub fn bind_card(id: u32, tab: Option<crate::model::TabId>, win: u32) {
    if let Some(h) = held().get_mut(&id) { h.owner = Some((tab, win)); }
}

fn card_json(id: u32, h: &Held) -> serde_json::Value {
    serde_json::json!({ "kind": "file", "id": id, "name": h.name, "origin": h.host, "high": h.risk.high, "why": h.risk.why })
}

/// Bài thử đọc toàn bộ thẻ đang chờ (không dùng để vẽ ở cửa sổ).
pub fn cards() -> Vec<serde_json::Value> {
    held().iter().rev().take(3).map(|(id, h)| card_json(*id, h)).collect()
}

/// Lọc theo tab/cửa sổ trước khi lấy ba thẻ mới nhất.
pub fn cards_for(visible: impl Fn(Option<crate::model::TabId>, u32) -> bool) -> Vec<serde_json::Value> {
    held().iter().rev().filter(|(_, h)| h.owner.is_some_and(|(t, w)| visible(t, w)))
        .take(3).map(|(id, h)| card_json(*id, h)).collect()
}

pub fn card_visible(id: u32, visible: impl Fn(Option<crate::model::TabId>, u32) -> bool) -> bool {
    held().get(&id).and_then(|h| h.owner).is_some_and(|(t, w)| visible(t, w))
}

pub fn keep(id: u32) {
    let h = held().remove(&id);
    if let Some(h) = h {
        crate::handlers::continue_download(id, &h.name, &h.cb);
    }
}

/// Bỏ file: thôi hỏi; vỏ huỷ lượt tải bằng DownloadItemCallback.
pub fn discard(id: u32) {
    held().remove(&id);
}
