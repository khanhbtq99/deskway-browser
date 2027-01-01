//! Chặn quảng cáo và theo dõi bằng adblock-rust (bộ máy của Brave),
//! đọc danh sách lọc kiểu EasyList / uBlock Origin.
//!
//! - Danh sách được tải về nền, lưu trong thư mục hồ sơ, cập nhật mỗi 4 ngày.
//! - Bộ máy đã biên dịch được lưu dạng nhị phân để lần sau khởi động gần như tức thì.
//! - Kiểm tra từng yêu cầu mạng chạy trên luồng IO của Chromium, không chặn giao diện.
//! - Danh sách nào không tải được hay hỏng thì ghi một thông báo để vỏ hiện toast
//!   (xem `take_notices`), thay vì im lặng dùng thiếu danh sách.

use crate::i18n::format as trf;
use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::Engine;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Duration, SystemTime};

/// Danh sách mặc định. ABPVN là danh sách cho trang Việt Nam.
pub const DEFAULT_LISTS: &[(&str, &str)] = &[
    ("EasyList", "https://easylist.to/easylist/easylist.txt"),
    ("EasyPrivacy", "https://easylist.to/easylist/easyprivacy.txt"),
    ("uBlock filters", "https://ublockorigin.github.io/uAssets/filters/filters.txt"),
    ("uBlock privacy", "https://ublockorigin.github.io/uAssets/filters/privacy.txt"),
    ("uBlock badware", "https://ublockorigin.github.io/uAssets/filters/badware.txt"),
    ("ABPVN", "https://raw.githubusercontent.com/abpvn/abpvn/master/filter/abpvn.txt"),
];

/// Bộ lọc dự phòng nhỏ, dùng khi chưa tải được danh sách (lần chạy đầu không mạng).
const FALLBACK: &str = include_str!("../assets/fallback-filters.txt");

const MAX_AGE: Duration = Duration::from_secs(4 * 24 * 3600);
/// Đổi tên khi bộ lọc dự phòng hay cách dựng thay đổi, để bản cập nhật dựng lại bộ máy
/// từ các danh sách đã có trên máy thay vì dùng bản cũ thêm tối đa 4 ngày.
const ENGINE_FILE: &str = "engine-2.dat";

/// Gắn các đoạn script cho luật `##+js(...)` (xem scriptlets.rs). Bộ máy lưu ra tệp không kèm chúng.
fn with_resources(mut e: Engine) -> Engine {
    e.use_resources(crate::scriptlets::resources());
    e
}

struct State {
    engine: RwLock<Engine>,
    enabled: AtomicBool,
    /// Trang người dùng tắt chặn (tên miền).
    allowlist: RwLock<HashSet<String>>,
    total_blocked: AtomicU64,
}

static STATE: OnceLock<State> = OnceLock::new();

fn state() -> &'static State {
    STATE.get_or_init(|| State {
        engine: RwLock::new(with_resources(Engine::new_with_filter_set(fallback_set()))),
        enabled: AtomicBool::new(true),
        allowlist: RwLock::new(HashSet::new()),
        total_blocked: AtomicU64::new(0),
    })
}

fn fallback_set() -> FilterSet {
    let mut set = FilterSet::new(false);
    set.add_filter_list(FALLBACK.to_string(), ParseOptions::default());
    add_test_filters(&mut set);
    set
}

/// Chỉ khi chạy thử: thêm luật riêng của bài thử (vd. một luật ##+js cho máy chủ cục bộ).
fn add_test_filters(set: &mut FilterSet) {
    if std::env::var_os("DESKWAY_SELFTEST").is_some() {
        if let Ok(extra) = std::env::var("DESKWAY_TEST_FILTERS") {
            set.add_filter_list(extra.replace(" ;; ", "\n"), ParseOptions::default());
        }
    }
}

pub fn set_enabled(on: bool) {
    state().enabled.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    state().enabled.load(Ordering::Relaxed)
}

pub fn total_blocked() -> u64 {
    state().total_blocked.load(Ordering::Relaxed)
}

pub fn set_allowlist(hosts: impl IntoIterator<Item = String>) {
    *state().allowlist.write().unwrap() = hosts.into_iter().collect();
}

pub fn is_allowed_site(host: &str) -> bool {
    state().allowlist.read().unwrap().contains(host)
}

/// Đổi kiểu tài nguyên của Chromium sang tên mà adblock-rust hiểu.
pub fn request_type(cef_resource_type: i32) -> &'static str {
    // Giá trị theo cef_resource_type_t.
    match cef_resource_type {
        0 => "document",
        1 => "subdocument",
        2 => "stylesheet",
        3 => "script",
        4 => "image",
        5 => "font",
        6 => "other",
        7 => "object",
        8 => "media",
        9 | 10 => "script", // worker, shared worker
        11 => "other",      // prefetch
        12 => "image",      // favicon
        13 => "xmlhttprequest",
        14 => "ping",
        15 => "script", // service worker
        16 => "other",  // CSP report
        17 => "object", // plugin
        19 => "document",
        20 => "subdocument",
        _ => "other",
    }
}

/// Có chặn yêu cầu này không. `source` là địa chỉ trang đang mở.
pub fn should_block(url: &str, source: &str, kind: &str) -> bool {
    let st = state();
    if !st.enabled.load(Ordering::Relaxed) || kind == "document" {
        return false;
    }
    if !(url.starts_with("http://") || url.starts_with("https://") || url.starts_with("ws")) {
        return false;
    }
    let host = crate::model::host_of(source);
    if !host.is_empty() && is_allowed_site(&host) {
        return false;
    }
    let Ok(req) = Request::new(url, source, kind, "GET") else {
        return false;
    };
    let blocked = st.engine.read().unwrap().check_network_request(&req).should_block();
    if blocked {
        st.total_blocked.fetch_add(1, Ordering::Relaxed);
    }
    blocked
}

/// CSS ẩn khung quảng cáo riêng cho trang này (lọc thẩm mỹ).
pub fn cosmetic_css(url: &str) -> Option<String> {
    let st = state();
    if !st.enabled.load(Ordering::Relaxed) || is_allowed_site(&crate::model::host_of(url)) {
        return None;
    }
    let res = st.engine.read().unwrap().url_cosmetic_resources(url);
    if res.hide_selectors.is_empty() {
        return None;
    }
    let mut sel: Vec<&str> = res
        .hide_selectors
        .iter()
        .map(|s| s.as_str())
        // Bỏ bộ chọn có ký tự có thể phá chuỗi JavaScript.
        .filter(|s| !s.contains('`') && !s.contains("</"))
        .collect();
    sel.sort_unstable();
    // Chia nhóm để một bộ chọn hỏng không làm hỏng cả khối CSS.
    let css: String = sel
        .chunks(100)
        .map(|c| format!("{}{{display:none!important}}\n", c.join(",")))
        .collect();
    Some(css)
}

/// Script cho luật `##+js(...)` của trang này, hoặc None. YouTube có mô-đun riêng (app.rs) nên bỏ qua.
pub fn injected_script(url: &str) -> Option<String> {
    let st = state();
    if !st.enabled.load(Ordering::Relaxed) || std::env::var_os("DESKWAY_COSM_OFF").is_some() {
        return None;
    }
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return None;
    }
    let host = crate::model::host_of(url);
    if is_allowed_site(&host) || host == "youtube.com" || host.ends_with(".youtube.com") {
        return None;
    }
    let js = st.engine.read().unwrap().url_cosmetic_resources(url).injected_script;
    (!js.trim().is_empty()).then_some(js)
}

/// Bỏ qua trang có CSP (trong tiêu đề) chặn script nội tuyến.
pub fn csp_skip(csp: &str) -> bool {
    !csp.trim().is_empty() && crate::scriptlets::csp_blocks_inline(csp)
}

/// Lọc thẩm mỹ chung (EasyList "##.ad-banner"...): trang báo các class và id nó có, trả về CSS ẩn những khung
/// trùng bộ lọc chung. Không có bước này thì khung quảng cáo đã chặn còn để lại khoảng trống lớn.
pub fn generic_css(url: &str, classes: &[String], ids: &[String]) -> Option<String> {
    let st = state();
    if !st.enabled.load(Ordering::Relaxed) || is_allowed_site(&crate::model::host_of(url)) {
        return None;
    }
    let eng = st.engine.read().unwrap();
    let res = eng.url_cosmetic_resources(url);
    if res.generichide {
        return None;
    }
    let mut sel: Vec<String> = eng
        .hidden_class_id_selectors(classes.iter(), ids.iter(), &res.exceptions)
        .into_iter()
        .filter(|s| !s.contains('`') && !s.contains("</") && !s.contains('{') && !s.contains('}'))
        .collect();
    if sel.is_empty() {
        return None;
    }
    sel.sort_unstable();
    Some(sel.chunks(100).map(|c| format!("{}{{display:none!important}}\n", c.join(","))).collect())
}

// ---------------- Tải và lưu danh sách ----------------

pub fn lists_dir(profile: &Path) -> PathBuf {
    profile.join("adblock")
}

fn file_name(url: &str) -> String {
    url.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        + ".txt"
}

fn fresh(path: &Path) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .map(|age| age < MAX_AGE)
        .unwrap_or(false)
}

/// Dựng bộ máy từ chữ của các danh sách.
pub fn build_engine(lists: &[String]) -> Engine {
    let mut set = FilterSet::new(false);
    for l in lists {
        set.add_filter_list(l.clone(), ParseOptions::default());
    }
    set.add_filter_list(FALLBACK.to_string(), ParseOptions::default());
    add_test_filters(&mut set);
    with_resources(Engine::new_with_filter_set(set))
}

/// Kết quả lấy một danh sách trong một đợt tải.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ListOutcome {
    /// Có bản dùng được và không phải tải hụt (bản còn mới, hoặc vừa tải xong).
    Ok,
    /// Không tải được bản mới, đang dùng bản cũ còn đọc được.
    StaleCopy,
    /// Không tải được và cũng không có bản cũ dùng được (thiếu, hỏng hay rỗng).
    Failed,
}

impl ListOutcome {
    /// Có tính là danh sách hụt cần báo không. Dùng bản cũ vẫn là chưa tải được bản mới.
    fn is_failed(self) -> bool {
        matches!(self, ListOutcome::StaleCopy | ListOutcome::Failed)
    }
}

/// Số danh sách hụt trong một đợt tải.
fn failed_count(outcomes: &[ListOutcome]) -> usize {
    outcomes.iter().filter(|o| o.is_failed()).count()
}

/// Chữ danh sách dùng được không: quá ngắn thì coi như hỏng hay trang lỗi, không phải danh sách lọc.
fn usable(text: Option<String>) -> Option<String> {
    text.filter(|t| t.len() > 100)
}

/// Chọn chữ cho một danh sách phải tải lại: bản vừa tải được, không thì bản cũ còn dùng được.
fn pick(downloaded: Option<String>, cached: Option<String>) -> (Option<String>, ListOutcome) {
    if let Some(t) = usable(downloaded) {
        (Some(t), ListOutcome::Ok)
    } else if let Some(t) = usable(cached) {
        (Some(t), ListOutcome::StaleCopy)
    } else {
        (None, ListOutcome::Failed)
    }
}

/// Chống báo trùng: chỉ báo khi tập danh sách hụt khác lần báo trước.
/// Một đợt tải đủ hết thì xoá nhớ, để lần hụt sau báo lại như một đợt mới.
#[derive(Default)]
struct NoticeGate {
    reported: HashSet<String>,
}

impl NoticeGate {
    /// Câu thông báo cho đợt tải này, hoặc None nếu không hụt hay đã báo đúng tình trạng này rồi.
    fn notice_for(&mut self, failed: &[String]) -> Option<String> {
        let set: HashSet<String> = failed.iter().cloned().collect();
        if set.is_empty() {
            self.reported.clear();
            return None;
        }
        if set == self.reported {
            return None;
        }
        let n = set.len().to_string();
        self.reported = set;
        // Không hẹn giờ thử lại trong phiên: chỉ thử lại khi mở Deskway lần sau
        // hay khi người dùng đổi danh sách, nên câu báo nói đúng như vậy.
        Some(trf(
            "Chưa tải được {n} danh sách chặn quảng cáo. Deskway sẽ thử lại khi mở lần sau",
            &[("n", &n)],
        ))
    }
}

static NOTICE_GATE: Mutex<Option<NoticeGate>> = Mutex::new(None);
static NOTICES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Lấy (và xoá) các thông báo danh sách chặn quảng cáo tải hụt, để vỏ hiện toast.
/// Vỏ gọi trong `push_now`, cùng chỗ với `safefile::take_notices`, khi thanh bên đã nạp xong.
pub fn take_notices() -> Vec<String> {
    std::mem::take(&mut *NOTICES.lock().unwrap())
}

/// Ghi thông báo cho một đợt tải, tối đa một câu và không lặp lại cùng tình trạng.
fn report_failed(failed: &[String]) {
    let mut gate = NOTICE_GATE.lock().unwrap();
    let gate = gate.get_or_insert_with(NoticeGate::default);
    if let Some(msg) = gate.notice_for(failed) {
        eprintln!("[deskway-blocker] {msg}");
        NOTICES.lock().unwrap().push(msg);
    }
}

/// Gọi một lần khi khởi động, trên luồng riêng.
/// 1. Nạp bộ máy đã lưu (nhanh). 2. Nếu danh sách cũ thì tải lại và dựng lại.
/// Danh sách hụt được báo qua `take_notices`; thử lại ở lần khởi động hay lần đổi
/// danh sách sau, theo lịch sẵn có, không thử dồn dập và không thêm yêu cầu mạng.
pub fn load_in_background(profile: PathBuf, urls: Vec<String>) {
    std::thread::Builder::new()
        .name("adblock-loader".into())
        .spawn(move || {
            let dir = lists_dir(&profile);
            let _ = std::fs::create_dir_all(&dir);
            let engine_path = dir.join(ENGINE_FILE);
            // Tệp bộ máy của bản trước (tên cũ) không còn dùng.
            let _ = std::fs::remove_file(dir.join("engine.dat"));

            let mut engine_loaded = false;
            if let Ok(bytes) = std::fs::read(&engine_path) {
                let mut e = Engine::default();
                if e.deserialize(&bytes).is_ok() {
                    *state().engine.write().unwrap() = with_resources(e);
                    engine_loaded = true;
                }
            }

            let all_fresh = fresh(&engine_path)
                && urls.iter().all(|u| fresh(&dir.join(file_name(u))));
            // Bộ máy đã lưu hỏng thì dựng lại từ các file danh sách còn mới ở máy,
            // không cần mạng, thay vì im lặng chạy bộ lọc dự phòng tới kỳ cập nhật sau.
            if all_fresh && engine_loaded {
                return;
            }

            use ureq::tls::{TlsConfig, TlsProvider};
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
                .timeout_global(Some(Duration::from_secs(30)))
                .build()
                .into();
            let mut texts = Vec::new();
            let mut outcomes = Vec::new();
            let mut failed: Vec<String> = Vec::new();
            for u in &urls {
                let path = dir.join(file_name(u));
                let (text, outcome) = if fresh(&path) {
                    // Bản còn mới mà không đọc được hay rỗng là file hỏng: tính là hụt,
                    // không tải bù ngay để khỏi thêm yêu cầu mạng ngoài lịch.
                    match usable(std::fs::read_to_string(&path).ok()) {
                        Some(t) => (Some(t), ListOutcome::Ok),
                        None => (None, ListOutcome::Failed),
                    }
                } else {
                    let downloaded = match agent.get(u).call().and_then(|mut r| r.body_mut().read_to_string()) {
                        Ok(t) if t.len() > 100 => {
                            let _ = std::fs::write(&path, &t);
                            Some(t)
                        }
                        _ => None,
                    };
                    // Mất mạng: dùng bản cũ nếu còn dùng được, nhưng vẫn tính là chưa tải được.
                    let cached = if downloaded.is_none() {
                        std::fs::read_to_string(&path).ok()
                    } else {
                        None
                    };
                    pick(downloaded, cached)
                };
                outcomes.push(outcome);
                if outcome.is_failed() {
                    failed.push(u.clone());
                }
                if let Some(t) = text {
                    texts.push(t);
                }
            }
            debug_assert_eq!(failed.len(), failed_count(&outcomes));
            // Báo cả khi không danh sách nào dùng được, trước khi giữ bộ lọc dự phòng.
            report_failed(&failed);
            if texts.is_empty() {
                return;
            }
            let engine = build_engine(&texts);
            let _ = std::fs::write(&engine_path, engine.serialize());
            *state().engine.write().unwrap() = engine;
        })
        .expect("spawn adblock thread");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_blocks_common_ad_hosts() {
        assert!(should_block(
            "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js",
            "https://vnexpress.net/",
            "script"
        ));
        assert!(!should_block("https://vnexpress.net/style.css", "https://vnexpress.net/", "stylesheet"));
        assert!(!should_block("https://doubleclick.net/", "https://vnexpress.net/", "document"));
    }

    #[test]
    fn generic_hiding_by_class_and_id() {
        let mut set = FilterSet::new(false);
        set.add_filter_list("##.ad-banner\n###top-ads\nexample.org#@#.ad-banner\n".to_string(), ParseOptions::default());
        let eng = Engine::new_with_filter_set(set);
        let ex = eng.url_cosmetic_resources("https://vnexpress.net/").exceptions;
        let sel = eng.hidden_class_id_selectors(["ad-banner", "title"], ["top-ads", "main"], &ex);
        assert!(sel.contains(&".ad-banner".to_string()) && sel.contains(&"#top-ads".to_string()) && sel.len() == 2, "{sel:?}");
        let ex = eng.url_cosmetic_resources("https://example.org/").exceptions;
        assert!(!eng.hidden_class_id_selectors(["ad-banner"], Vec::<String>::new(), &ex).contains(&".ad-banner".to_string()));
    }

    #[test]
    fn counts_failed_lists_including_stale_copies() {
        use ListOutcome::*;
        assert_eq!(failed_count(&[]), 0);
        assert_eq!(failed_count(&[Ok, Ok]), 0);
        // Còn bản cũ dùng được vẫn tính là hụt: người dùng cần biết dữ liệu đang cũ.
        assert_eq!(failed_count(&[Ok, StaleCopy, Failed, Ok, StaleCopy]), 3);
        assert_eq!(failed_count(&[Failed, Failed]), 2);
    }

    #[test]
    fn pick_prefers_download_then_stale_copy() {
        let big = "x".repeat(101);
        let (text, outcome) = pick(Some(big.clone()), Some("y".repeat(101)));
        assert_eq!((text.as_deref(), outcome), (Some(big.as_str()), ListOutcome::Ok));
        // Tải hụt hay tải về quá ngắn đều rơi xuống bản cũ.
        for downloaded in [None, Some("hỏng".to_string())] {
            let (text, outcome) = pick(downloaded, Some(big.clone()));
            assert_eq!((text.as_deref(), outcome), (Some(big.as_str()), ListOutcome::StaleCopy));
        }
        // Bản cũ cũng hỏng hay rỗng thì không còn gì dùng được.
        for cached in [None, Some(String::new()), Some("ngắn".to_string())] {
            assert_eq!(pick(None, cached), (None, ListOutcome::Failed));
        }
    }

    #[test]
    fn notice_once_per_failure_state() {
        let mut gate = NoticeGate::default();
        let two = vec!["https://a.test/list.txt".to_string(), "https://b.test/list.txt".to_string()];
        assert_eq!(
            gate.notice_for(&two).as_deref(),
            Some("Chưa tải được 2 danh sách chặn quảng cáo. Deskway sẽ thử lại khi mở lần sau")
        );
        // Thử lại mà vẫn hụt đúng hai danh sách đó thì không báo nữa, kể cả đổi thứ tự.
        assert_eq!(gate.notice_for(&two), None);
        assert_eq!(gate.notice_for(&[two[1].clone(), two[0].clone()]), None);
        // Tình trạng đổi (hụt thêm một danh sách) thì báo lại với số mới.
        let three = [two.clone(), vec!["https://c.test/list.txt".to_string()]].concat();
        assert!(gate.notice_for(&three).unwrap().contains("3 danh sách"));
        // Tải đủ hết thì không báo, và đợt hụt sau đó lại được báo như đợt mới.
        assert_eq!(gate.notice_for(&[]), None);
        assert!(gate.notice_for(&two).is_some());
    }

    #[test]
    fn type_mapping() {
        assert_eq!(request_type(3), "script");
        assert_eq!(request_type(13), "xmlhttprequest");
        assert_eq!(request_type(1), "subdocument");
    }

    /// Chạy với danh sách thật: DESKWAY_LISTS=/đường/dẫn cargo test --release real_lists -- --nocapture
    #[test]
    fn real_lists() {
        let Ok(dir) = std::env::var("DESKWAY_LISTS") else { return };
        let mut texts = vec![];
        for e in std::fs::read_dir(&dir).unwrap() {
            texts.push(std::fs::read_to_string(e.unwrap().path()).unwrap());
        }
        let rules: usize = texts.iter().map(|t| t.lines().count()).sum();
        let rss = || std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmRSS")).map(|l| l.to_string())).unwrap_or_default();
        println!("trước: {}", rss());
        let t0 = std::time::Instant::now();
        let engine = build_engine(&texts);
        let build = t0.elapsed();
        let bytes = engine.serialize();
        let t1 = std::time::Instant::now();
        let mut e2 = Engine::default();
        e2.deserialize(&bytes).unwrap();
        let load = t1.elapsed();
        drop(engine);
        println!("sau khi nạp bộ máy: {}", rss());

        let cases = [
            ("https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js", "https://dantri.com.vn/", "script", true),
            ("https://securepubads.g.doubleclick.net/tag/js/gpt.js", "https://vnexpress.net/", "script", true),
            ("https://www.google-analytics.com/analytics.js", "https://tuoitre.vn/", "script", true),
            ("https://connect.facebook.net/en_US/fbevents.js", "https://shopee.vn/", "script", true),
            ("https://vnexpress.net/thoi-su", "https://vnexpress.net/", "subdocument", false),
            ("https://s1.vnecdn.net/vnexpress/restruct/c/v2/css/main.css", "https://vnexpress.net/", "stylesheet", false),
            ("https://www.youtube.com/s/player/abc/base.js", "https://www.youtube.com/", "script", false),
        ];
        let mut ok = 0;
        for (u, s, k, want) in cases {
            let r = Request::new(u, s, k, "GET").unwrap();
            let got = e2.check_network_request(&r).should_block();
            println!("{} {u}", if got { "CHẶN " } else { "cho qua" });
            if got == want {
                ok += 1;
            }
        }
        let n = 20_000;
        let reqs: Vec<Request> = (0..n)
            .map(|i| {
                Request::new(
                    &format!("https://cdn{}.example{}.com/assets/img_{}.png?x={}", i % 7, i % 13, i, i),
                    "https://vnexpress.net/",
                    "image",
                    "GET",
                )
                .unwrap()
            })
            .collect();
        let t2 = std::time::Instant::now();
        for r in &reqs {
            std::hint::black_box(e2.check_network_request(r));
        }
        let per = t2.elapsed() / n;
        let css = e2.url_cosmetic_resources("https://vnexpress.net/").hide_selectors.len();
        println!(
            "dòng lọc: {rules}, dựng: {build:?}, file engine: {} KB, nạp lại: {load:?}, kiểm 1 yêu cầu: {per:?}, bộ chọn ẩn cho vnexpress: {css}, đúng {ok}/{}",
            bytes.len() / 1024,
            cases.len()
        );
        assert_eq!(ok, cases.len());
    }
    /// Đếm hụt: mọi danh sách không tải được bản mới đều tính, kể cả còn bản cũ.
    /// Bổ sung các biên phần A chưa phủ: một danh sách duy nhất, toàn bộ đều hụt
    /// nhưng vẫn còn bản cũ dùng được, và thứ tự không ảnh hưởng kết quả đếm.
    #[test]
    fn failed_count_edges_all_stale_and_single() {
        use ListOutcome::*;
        assert_eq!(failed_count(&[StaleCopy]), 1);
        assert_eq!(failed_count(&[Failed]), 1);
        assert_eq!(failed_count(&[Ok]), 0);
        // Cả 6 danh sách mặc định đều hụt bản mới nhưng còn bản cũ: vẫn báo đủ 6,
        // không phải 0 chỉ vì bộ máy vẫn chạy bằng dữ liệu cũ.
        assert_eq!(failed_count(&[StaleCopy; 6]), 6);
        assert_eq!(failed_count(&[Failed; 6]), 6);
        // Đảo thứ tự cùng một đợt không đổi số hụt.
        let a = [Ok, Failed, StaleCopy, Ok];
        let b = [StaleCopy, Ok, Ok, Failed];
        assert_eq!(failed_count(&a), failed_count(&b));
        assert_eq!(failed_count(&a), 2);
    }

    /// Rút thông báo chờ đúng một lần, kiểu safefile::take_notices():
    /// rút lần đầu được câu báo, rút lần hai rỗng; đợt hụt y hệt không sinh
    /// câu mới; đợt tải đủ hết xoá nhớ nên đợt hụt sau lại được báo.
    /// Đây là test duy nhất chạm hàng đợi toàn cục NOTICES/NOTICE_GATE nên phải
    /// giữ nguyên thành MỘT test tuần tự (test chạy song song sẽ tranh nhau
    /// hàng đợi), và rút sạch hàng đợi ngay đầu test.
    #[test]
    fn take_notices_drains_once_and_rearms_after_success() {
        let _ = take_notices(); // dọn thông báo còn sót từ test khác, nếu có
        let two = vec![
            "https://d.test/mot.txt".to_string(),
            "https://d.test/hai.txt".to_string(),
        ];

        report_failed(&two);
        let first = take_notices();
        assert_eq!(first.len(), 1, "{first:?}");
        assert!(first[0].contains('2'), "{}", first[0]);
        // Rút lần hai: rỗng, toast không hiện lại.
        assert!(take_notices().is_empty());

        // Đợt sau vẫn hụt đúng hai danh sách đó: không báo lại.
        report_failed(&two);
        assert!(take_notices().is_empty());

        // Tình trạng đổi (chỉ còn một danh sách hụt): báo lại với số mới.
        report_failed(&two[..1]);
        let changed = take_notices();
        assert_eq!(changed.len(), 1, "{changed:?}");
        assert!(changed[0].contains('1'), "{}", changed[0]);
        assert!(take_notices().is_empty());

        // Một đợt tải đủ hết không sinh thông báo, và xoá nhớ chống trùng:
        // đợt hụt sau đó được báo lại như đợt mới.
        report_failed(&[]);
        assert!(take_notices().is_empty());
        report_failed(&two);
        assert_eq!(take_notices().len(), 1);
        assert!(take_notices().is_empty());
    }

    /// Địa chỉ trùng trong cấu hình: số trong câu báo đếm địa chỉ duy nhất,
    /// trong khi failed_count đếm từng kết quả. Ghi lại hành vi hiện tại của
    /// phần A để tích hợp chốt có chủ ý (đề xuất D: giữ nguyên, vì người dùng
    /// nghĩ theo danh sách phân biệt; chỉ cần hai con số không lệch khi không
    /// có địa chỉ trùng, điều test trên và test của A đã phủ).
    #[test]
    fn notice_counts_unique_urls_when_configured_twice() {
        let mut gate = NoticeGate::default();
        let dup = vec![
            "https://d.test/trung.txt".to_string(),
            "https://d.test/trung.txt".to_string(),
        ];
        let msg = gate.notice_for(&dup).expect("có hụt thì phải báo");
        assert!(msg.contains('1'), "{msg}");
        assert_eq!(failed_count(&[ListOutcome::Failed, ListOutcome::Failed]), 2);
    }

    #[test]
    fn scriptlets_for_vnexpress() {
        let mut eng = build_engine(&[]);
        let js = eng.url_cosmetic_resources("https://vnexpress.net/").injected_script;
        assert!(js.contains("dwSetConstant(\"adblock\", \"2\")"), "{js}");
        assert!(js.contains("function dwChain("));
        assert!(eng.url_cosmetic_resources("https://example.org/").injected_script.is_empty());
        // Tên chưa hỗ trợ thì bỏ qua, không làm hỏng cả khối.
        let mut set = FilterSet::new(false);
        set.add_filter_list("a.test##+js(trusted-set, x, 1)\na.test##+js(aopr, foo)\n".to_string(), ParseOptions::default());
        eng = with_resources(Engine::new_with_filter_set(set));
        let js = eng.url_cosmetic_resources("https://a.test/").injected_script;
        assert!(js.contains("dwAbortOnRead(\"foo\")") && !js.contains("trusted"), "{js}");
    }

}
