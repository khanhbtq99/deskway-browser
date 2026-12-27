//! Chặn quảng cáo và theo dõi bằng adblock-rust (bộ máy của Brave),
//! đọc danh sách lọc kiểu EasyList / uBlock Origin.
//!
//! - Danh sách được tải về nền, lưu trong thư mục hồ sơ, cập nhật mỗi 4 ngày.
//! - Bộ máy đã biên dịch được lưu dạng nhị phân để lần sau khởi động gần như tức thì.
//! - Kiểm tra từng yêu cầu mạng chạy trên luồng IO của Chromium, không chặn giao diện.

use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::Engine;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{OnceLock, RwLock};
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
const ENGINE_FILE: &str = "engine.dat";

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
        engine: RwLock::new(Engine::new_with_filter_set(fallback_set())),
        enabled: AtomicBool::new(true),
        allowlist: RwLock::new(HashSet::new()),
        total_blocked: AtomicU64::new(0),
    })
}

fn fallback_set() -> FilterSet {
    let mut set = FilterSet::new(false);
    set.add_filter_list(FALLBACK.to_string(), ParseOptions::default());
    set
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
    Engine::new_with_filter_set(set)
}

/// Gọi một lần khi khởi động, trên luồng riêng.
/// 1. Nạp bộ máy đã lưu (nhanh). 2. Nếu danh sách cũ thì tải lại và dựng lại.
pub fn load_in_background(profile: PathBuf, urls: Vec<String>) {
    std::thread::Builder::new()
        .name("adblock-loader".into())
        .spawn(move || {
            let dir = lists_dir(&profile);
            let _ = std::fs::create_dir_all(&dir);
            let engine_path = dir.join(ENGINE_FILE);

            if let Ok(bytes) = std::fs::read(&engine_path) {
                let mut e = Engine::default();
                if e.deserialize(&bytes).is_ok() {
                    *state().engine.write().unwrap() = e;
                }
            }

            let all_fresh = fresh(&engine_path)
                && urls.iter().all(|u| fresh(&dir.join(file_name(u))));
            if all_fresh {
                return;
            }

            use ureq::tls::{TlsConfig, TlsProvider};
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
                .timeout_global(Some(Duration::from_secs(30)))
                .build()
                .into();
            let mut texts = Vec::new();
            for u in &urls {
                let path = dir.join(file_name(u));
                let text = if fresh(&path) {
                    std::fs::read_to_string(&path).ok()
                } else {
                    match agent.get(u).call().and_then(|mut r| r.body_mut().read_to_string()) {
                        Ok(t) if t.len() > 100 => {
                            let _ = std::fs::write(&path, &t);
                            Some(t)
                        }
                        // Mất mạng: dùng bản cũ nếu có.
                        _ => std::fs::read_to_string(&path).ok(),
                    }
                };
                if let Some(t) = text {
                    texts.push(t);
                }
            }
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
}
