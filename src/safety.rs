//! Cảnh báo trang lừa đảo, mã độc và file tải về nguy hiểm.
//!
//! Mọi việc so khớp chạy trên máy: Deskway chỉ TẢI danh sách về, không gửi địa chỉ đang xem đi đâu.
//!
//! Ba nguồn:
//! 1. Danh sách quốc tế HaGeZi "Threat Intelligence Feeds – medium" (GPL-3.0), tải mỗi ngày từ chính nơi phát
//!    hành, không đóng gói trong Deskway. Trong bộ nhớ chỉ giữ mã băm 8 byte của từng tên miền (khoảng 2 MB).
//! 2. Danh sách tên miền giả đã được cơ quan chức năng, báo chí Việt Nam nêu (dự án PhishFinder, MIT), kèm sẵn
//!    và làm mới mỗi ngày.
//! 3. Nhận ra địa chỉ nhái ngân hàng, bưu chính, cơ quan nhà nước Việt Nam ngay từ tên miền.
//!
//! Danh sách thiếu, hỏng hay cũ thì vẫn duyệt web bình thường: phần nào còn dùng được thì dùng.

use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Nơi tải danh sách quốc tế: địa chỉ thứ hai là bản chính trên GitHub, dùng khi CDN lỗi.
const LIST_URLS: &[&str] = &[
    "https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/wildcard/tif.medium-onlydomains.txt",
    "https://raw.githubusercontent.com/hagezi/dns-blocklists/main/wildcard/tif.medium-onlydomains.txt",
];
const VN_URL: &str = "https://raw.githubusercontent.com/DevVoid-echoi/PhishFinder/main/data/blacklist_manual.txt";
const VN_BUNDLED: &str = include_str!("../assets/vn-scam.txt");

const MAX_AGE: u64 = 24 * 3600;
const RETRY: Duration = Duration::from_secs(30 * 60);
/// Danh sách tải về phải nằm trong khoảng này, nếu không coi là hỏng và giữ bản cũ.
const LIST_RANGE: std::ops::Range<usize> = 20_000..3_000_000;
const VN_RANGE: std::ops::Range<usize> = 20..50_000;

/// Địa chỉ để xem thử trang cảnh báo (không có trang thật nào ở đây).
const TEST_HOST: &str = "canh-bao-thu.deskway.test";
/// Trang thử công khai mà các trình duyệt dùng để kiểm tra cảnh báo lừa đảo (chỉ đúng các đường dẫn này,
/// không phải cả tên miền): người dùng tự kiểm được cảnh báo của Deskway có chạy không.
const PUBLIC_TEST_PAGES: &[(&str, &str)] = &[
    ("testsafebrowsing.appspot.com", "/s/phishing.html"),
    ("testsafebrowsing.appspot.com", "/s/malware.html"),
    ("www.amtso.org", "/check-desktop-phishing-page"),
    ("amtso.org", "/check-desktop-phishing-page"),
];

fn public_test_page(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else { return false };
    let Some(h) = u.host_str() else { return false };
    PUBLIC_TEST_PAGES.iter().any(|(th, p)| h.eq_ignore_ascii_case(th) && u.path().trim_end_matches('/') == p.trim_end_matches('/'))
}

/// Không bao giờ cảnh báo theo danh sách: trang lớn và nền tảng dùng chung. Danh sách mới mà chứa từ ba tên
/// trong này trở lên thì là danh sách hỏng.
const NEVER: &[&str] = &[
    "google.com", "google.com.vn", "youtube.com", "gmail.com", "gstatic.com", "googleapis.com", "facebook.com", "messenger.com", "fbcdn.net",
    "instagram.com", "whatsapp.com", "tiktok.com", "microsoft.com", "live.com", "office.com", "bing.com", "apple.com", "icloud.com",
    "github.com", "githubusercontent.com", "github.io", "gitlab.com", "cloudflare.com", "wikipedia.org", "x.com", "telegram.org", "t.me",
    "zalo.me", "zaloapp.com", "coccoc.com", "shopee.vn", "lazada.vn", "tiki.vn", "momo.vn", "vnexpress.net", "dantri.com.vn", "tuoitre.vn",
    "thanhnien.vn", "vietnamnet.vn", "znews.vn", "cafef.vn", "24h.com.vn", "kenh14.vn", "vnpt.vn", "viettel.vn", "fpt.vn",
    "deskmark.cv", "blogspot.com", "wordpress.com", "weebly.com", "vercel.app", "netlify.app", "pages.dev", "web.app",
    "gov.vn", "edu.vn", "com.vn", "net.vn", "org.vn",
];

/// Tên hay bị nhái: (chữ trong tên miền, tên hiện cho người đọc, tên miền thật đang dùng). Tên miền đầu tiên là
/// trang được gợi ý mở thay; đã đối chiếu với danh sách trang có người dùng thật của Chrome (CrUX, 11/2026).
const BRANDS: &[(&str, &str, &[&str])] = &[
    ("vietcombank", "Vietcombank", &["vietcombank.com.vn"]),
    ("vietinbank", "VietinBank", &["vietinbank.vn"]),
    ("techcombank", "Techcombank", &["techcombank.com", "techcombank.com.vn"]),
    ("agribank", "Agribank", &["agribank.com.vn", "agribank.com.ph"]),
    ("sacombank", "Sacombank", &["sacombank.com.vn", "sacombank.com", "sacombank-sbj.com"]),
    ("vpbank", "VPBank", &["vpbank.com.vn", "vpbank.com", "vpbank.dev"]),
    ("tpbank", "TPBank", &["tpb.vn", "tpb.com.vn"]),
    ("mbbank", "MB Bank", &["mbbank.com.vn"]),
    ("hdbank", "HDBank", &["hdbank.com.vn"]),
    ("bidv", "BIDV", &["bidv.com.vn", "bidv.vn"]),
    ("lpbank", "LPBank", &["lpbank.com.vn"]),
    ("pvcombank", "PVcomBank", &["pvcombank.com.vn"]),
    ("namabank", "Nam A Bank", &["namabank.com.vn"]),
    ("kienlongbank", "KienlongBank", &["kienlongbank.com"]),
    ("baovietbank", "BAOVIET Bank", &["baovietbank.vn"]),
    ("vietbank", "Vietbank", &["vietbank.com.vn"]),
    ("zalopay", "ZaloPay", &["zalopay.vn"]),
    ("vnpay", "VNPAY", &["vnpay.vn"]),
    ("viettelpay", "Viettel Money", &["viettelmoney.vn"]),
    ("viettelmoney", "Viettel Money", &["viettelmoney.vn"]),
    ("vietnampost", "Vietnam Post", &["vnpost.vn", "vietnampost.vn"]),
    ("vnpost", "Vietnam Post", &["vnpost.vn", "vietnampost.vn"]),
    ("viettelpost", "Viettel Post", &["viettelpost.com.vn", "viettelpost.vn"]),
    ("giaohangtietkiem", "Giao Hàng Tiết Kiệm", &["ghtk.vn", "giaohangtietkiem.vn"]),
    ("giaohangnhanh", "Giao Hàng Nhanh", &["ghn.vn"]),
    ("dienmayxanh", "Điện Máy Xanh", &["dienmayxanh.com", "thodienmayxanh.com"]),
    ("thegioididong", "Thế Giới Di Động", &["thegioididong.com"]),
];

/// Dịch vụ nhà nước: trang thật luôn kết thúc bằng .gov.vn (Chính phủ có thêm chinhphu.vn, baochinhphu.vn).
const GOV: &[(&str, &str)] = &[
    ("vneid", "vneid.gov.vn"), ("dichvucong", "dichvucong.gov.vn"), ("bocongan", "bocongan.gov.vn"), ("thuedientu", "thuedientu.gdt.gov.vn"),
    ("botaichinh", "mof.gov.vn"), ("baohiemxahoi", "baohiemxahoi.gov.vn"), ("vssid", "baohiemxahoi.gov.vn"), ("tongcucthue", "gdt.gov.vn"),
    ("cucthue", "gdt.gov.vn"), ("congthue", "gdt.gov.vn"), ("chinhphu", "chinhphu.vn"), ("cuccsgt", ""), ("canhsatgiaothong", ""),
    ("dancuquocgia", ""), ("cancuoccongdan", ""), ("dinhdanhdientu", "vneid.gov.vn"), ("thongtincutru", "dichvucong.gov.vn"),
    ("dulieucutru", "dichvucong.gov.vn"), ("dichvucutru", "dichvucong.gov.vn"), ("toaannhandan", ""), ("vienkiemsat", ""),
];
/// "gov" dính với một trong các chữ này trong tên miền không phải .gov.vn.
const GOV_WORDS: &[&str] = &["gplx", "thue", "congan", "dichvucong", "vneid", "csgt", "bhxh", "baohiem", "cancuoc", "cccd", "chinhphu", "vnagov", "govvn"];
/// Chữ hay ghép trước tên ngân hàng ("dangnhapbidv", "app-mbbank"): tên ngắn chỉ tính khi đứng đầu, sau dấu gạch,
/// sau chữ số hoặc sau một trong các chữ này. Nhờ vậy otpbank, cimbbank không bị tính nhầm.
const PRE: &[&str] = &["app", "web", "my", "the", "tk", "bca", "cskh", "hotro", "dangnhap", "online", "ebank", "ibank", "smart", "vi", "vay", "kh", "nhan", "nganhang", "tindung", "canhan", "hethong", "cong", "khai", "kekhai", "dangky", "cap"];

#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// Danh sách lừa đảo, mã độc quốc tế.
    List,
    /// Đã được cảnh báo ở Việt Nam.
    Vietnam,
    /// Địa chỉ nhái một tên quen: (tên, trang thật hoặc rỗng).
    Lookalike(&'static str, &'static str),
    /// Địa chỉ giả trang cơ quan nhà nước: trang thật hoặc rỗng.
    Government(&'static str),
    Test,
}

struct Lists {
    /// Mã băm 8 byte, đã sắp xếp.
    hashes: Vec<u64>,
    vn: HashSet<String>,
    updated: u64,
    etag: String,
    error: String,
    busy: bool,
}

struct State {
    lists: RwLock<Lists>,
    enabled: AtomicBool,
    downloads: AtomicBool,
    /// "Vẫn vào": chỉ trong bộ nhớ, tắt Deskway là hết.
    session_ok: RwLock<HashSet<String>>,
    /// "Không cảnh báo trang này nữa" (trong cài đặt).
    always_ok: RwLock<HashSet<String>>,
    loaded: (Mutex<bool>, Condvar),
    wake: (Mutex<bool>, Condvar),
}

fn state() -> &'static State {
    static S: OnceLock<State> = OnceLock::new();
    S.get_or_init(|| State {
        lists: RwLock::new(Lists { hashes: vec![], vn: parse_domains(VN_BUNDLED), updated: 0, etag: String::new(), error: String::new(), busy: false }),
        enabled: AtomicBool::new(true),
        downloads: AtomicBool::new(true),
        session_ok: Default::default(),
        always_ok: Default::default(),
        loaded: (Mutex::new(true), Condvar::new()),
        wake: (Mutex::new(false), Condvar::new()),
    })
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------------- So khớp ----------------

fn hash(domain: &str) -> u64 {
    let d = Sha256::digest(domain.as_bytes());
    u64::from_le_bytes(d[..8].try_into().unwrap())
}

/// Tên máy chủ của địa chỉ http(s), chữ thường, dạng punycode. IP và localhost trả về None.
fn host(url: &str) -> Option<String> {
    let low = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    if !low.starts_with("http://") && !low.starts_with("https://") {
        return None;
    }
    let u = url::Url::parse(url).ok()?;
    match u.host()? {
        url::Host::Domain(d) => {
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            (d.contains('.')).then_some(d)
        }
        _ => None,
    }
}

/// Tên miền đăng ký được ("a.b.com.vn" → "b.com.vn").
fn root(h: &str) -> String {
    addr::parse_domain_name(h).ok().and_then(|d| d.root().map(str::to_string)).unwrap_or_else(|| h.to_string())
}

/// Tên và mọi tên cha của nó, trừ phần đuôi cuối cùng.
fn parents(h: &str) -> impl Iterator<Item = &str> {
    let n = h.matches('.').count();
    std::iter::successors(Some(h), |x| x.split_once('.').map(|(_, r)| r)).take(n.max(1))
}

fn within(h: &str, domain: &str) -> bool {
    h == domain || (h.len() > domain.len() && h.ends_with(domain) && h.as_bytes()[h.len() - domain.len() - 1] == b'.')
}

fn never(h: &str) -> bool {
    NEVER.contains(&h) || BRANDS.iter().any(|(_, _, o)| o.contains(&h))
}

/// Có đáng cảnh báo không, chưa xét người dùng đã cho qua.
pub fn verdict(url: &str) -> Option<Why> {
    let h = host(url)?;
    if within(&h, TEST_HOST) || public_test_page(url) {
        return Some(Why::Test);
    }
    {
        let l = state().lists.read().unwrap();
        for p in parents(&h) {
            if never(p) {
                break;
            }
            if l.vn.contains(p) {
                return Some(Why::Vietnam);
            }
            if !l.hashes.is_empty() && l.hashes.binary_search(&hash(p)).is_ok() {
                return Some(Why::List);
            }
        }
    }
    lookalike(&h)
}

/// Có chặn lại để cảnh báo không (đang bật, và người dùng chưa chọn "Vẫn vào").
pub fn block(url: &str) -> Option<Why> {
    let st = state();
    if !st.enabled.load(Ordering::Relaxed) || !url.get(..4).is_some_and(|s| s.eq_ignore_ascii_case("http")) {
        return None;
    }
    wait_loaded();
    let v = verdict(url)?;
    let r = root(&host(url)?);
    let ok = st.session_ok.read().unwrap().contains(&r) || st.always_ok.read().unwrap().contains(&r);
    (!ok).then_some(v)
}

/// Địa chỉ nhái tên Việt Nam quen thuộc.
fn lookalike(h: &str) -> Option<Why> {
    if within(h, "gov.vn") || within(h, "chinhphu.vn") || within(h, "baochinhphu.vn") {
        return None;
    }
    if gov_vn_inside(h) {
        let real = GOV.iter().find(|(t, _)| h.contains(t)).map(|(_, r)| *r).unwrap_or("");
        return Some(Why::Government(real));
    }
    if BRANDS.iter().any(|(_, _, o)| o.iter().any(|d| within(h, d))) {
        return None;
    }
    // "vietcombank.com.vn.xac-thuc.top": tên thật nằm ở phần tên miền phụ.
    for (_, name, official) in BRANDS {
        if official.iter().any(|d| format!(".{h}.").contains(&format!(".{d}."))) {
            return Some(Why::Lookalike(name, official[0]));
        }
    }
    let r = root(h);
    let label = r.split('.').next().unwrap_or("").to_string();
    let vn = r.ends_with(".vn");
    let mut forms = vec![label.clone()];
    let mut foreign = false;
    if label.starts_with("xn--") {
        // Chữ Kirin, Hy Lạp trông giống chữ La-tinh ("vіetcombank" với chữ і Kirin).
        let (uni, _) = idna::domain_to_unicode(&label);
        foreign = uni.chars().any(|c| ('\u{370}'..'\u{530}').contains(&c));
        forms = vec![uni.chars().map(latin).collect()];
    } else {
        let folded: String = label.replace("rn", "m").replace("vv", "w").chars().map(digit_letter).collect();
        if folded != label {
            forms.push(folded);
        }
    }
    for f in &forms {
        if f.contains("gov") && GOV_WORDS.iter().any(|w| f.contains(w)) {
            let real = GOV.iter().find(|(t, _)| f.contains(t)).map(|(_, r)| *r).unwrap_or("");
            return Some(Why::Government(real));
        }
        // Tên miền .vn phải đăng ký có giấy tờ, và nhiều công ty con, đại lý thật mang tên ngân hàng: không đoán.
        if vn && !foreign {
            continue;
        }
        if let Some((_, name, official)) = BRANDS.iter().find(|(t, _, _)| has_token(f, t)) {
            return Some(Why::Lookalike(name, official[0]));
        }
        if let Some((_, real)) = GOV.iter().find(|(t, _)| has_token(f, t)) {
            return Some(Why::Government(real));
        }
    }
    None
}

/// "gov.vn", "gov-vn" hay "govvn" đứng riêng ở giữa địa chỉ (không phải ở cuối).
fn gov_vn_inside(h: &str) -> bool {
    let edge = |c: Option<u8>| matches!(c, None | Some(b'.') | Some(b'-'));
    let b = h.as_bytes();
    h.match_indices("gov").any(|(i, _)| {
        let mut j = i + 3;
        if matches!(b.get(j), Some(b'.') | Some(b'-')) {
            j += 1;
        }
        edge(i.checked_sub(1).map(|k| b[k])) && h[j..].starts_with("vn") && edge(b.get(j + 2).copied())
    })
}

fn has_token(label: &str, t: &str) -> bool {
    label.match_indices(t).any(|(i, _)| {
        let before = &label[..i];
        let after = &label[i + t.len()..];
        // "bidvest", "bidvertiser" là tên khác; "chinhphuc" là chinh phục.
        if (t == "bidv" && after.bytes().take_while(u8::is_ascii_alphabetic).count() >= 3) || (t == "chinhphu" && after.starts_with('c')) {
            return false;
        }
        t.len() >= 9 || before.is_empty() || before.ends_with(|c: char| c == '-' || c.is_ascii_digit()) || PRE.iter().any(|p| before.ends_with(p))
    })
}

fn digit_letter(c: char) -> char {
    match c {
        '0' => 'o',
        '1' => 'l',
        '3' => 'e',
        '4' => 'a',
        '5' => 's',
        _ => c,
    }
}

fn latin(c: char) -> char {
    match c {
        'а' | 'α' => 'a', 'с' | 'ϲ' => 'c', 'ԁ' => 'd', 'е' | 'ε' => 'e', 'һ' => 'h', 'і' | 'ι' => 'i', 'ј' => 'j', 'к' | 'κ' => 'k',
        'м' => 'm', 'п' => 'n', 'о' | 'ο' => 'o', 'р' | 'ρ' => 'p', 'ѕ' => 's', 'т' | 'τ' => 't', 'ν' | 'ѵ' => 'v', 'в' | 'β' => 'b',
        'х' | 'χ' => 'x', 'у' | 'γ' => 'y', 'ӏ' => 'l', 'ԛ' => 'q', 'ԝ' => 'w', 'г' => 'r',
        _ => c,
    }
}

// ---------------- Người dùng cho qua ----------------

pub fn set_enabled(on: bool) {
    let was = state().enabled.swap(on, Ordering::Relaxed);
    if on && !was {
        update_now();
    }
}

pub fn set_downloads(on: bool) {
    state().downloads.store(on, Ordering::Relaxed);
}

pub fn set_always_ok(sites: impl IntoIterator<Item = String>) {
    *state().always_ok.write().unwrap() = sites.into_iter().collect();
}

/// Tên miền được cho qua khi người dùng chọn "Vẫn vào".
pub fn site_of(url: &str) -> Option<String> {
    host(url).map(|h| root(&h))
}

pub fn allow_session(url: &str) {
    if let Some(r) = site_of(url) {
        state().session_ok.write().unwrap().insert(r);
    }
}

// ---------------- Trang cảnh báo ----------------

fn page_base() -> String {
    crate::shell::ui_url().replace("sidebar.html", "blocked.html")
}

fn enc(v: &str) -> String {
    url::form_urlencoded::byte_serialize(v.as_bytes()).collect()
}

pub fn page_url(url: &str, why: &Why, theme: &str, look: &str) -> String {
    let (k, name, real) = match why {
        Why::List => ("list", "", ""),
        Why::Vietnam => ("vn", "", ""),
        Why::Lookalike(n, r) => ("nhai", *n, *r),
        Why::Government(r) => ("gov", "", *r),
        Why::Test => ("thu", "", ""),
    };
    format!("{}?u={}&k={k}&n={}&o={}&t={}&l={}&d={}", page_base(), enc(url), enc(name), enc(real), enc(theme), enc(look), enc(&site_of(url).unwrap_or_default()))
}

fn page_params(page: &str) -> Option<Vec<(String, String)>> {
    // So theo đuôi đường dẫn như is_sidebar_page: địa chỉ file trên Windows có thể khác cách viết.
    let (path, q) = page.split_once('?')?;
    if !path.get(..5)?.eq_ignore_ascii_case("file:") || !path.to_ascii_lowercase().ends_with("/ui/blocked.html") {
        return None;
    }
    Some(url::form_urlencoded::parse(q.split('#').next().unwrap_or("").as_bytes()).into_owned().collect())
}

fn param(p: &[(String, String)], k: &str) -> String {
    p.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone()).unwrap_or_default()
}

/// Đang ở trang cảnh báo: địa chỉ trang bị chặn.
pub fn original_of(page: &str) -> Option<String> {
    let u = param(&page_params(page)?, "u");
    (!u.is_empty()).then_some(u)
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Back,
    Go(String),
    Always(String),
    Real(String),
}

/// Nút trên trang cảnh báo là liên kết "blocked.html?act=...". Chỉ nhận khi đang đứng ở chính trang cảnh báo; địa chỉ
/// lấy từ trang đang đứng, không lấy từ liên kết.
pub fn action(link: &str, from: &str) -> Option<Action> {
    let act = param(&page_params(link)?, "act");
    let cur = page_params(from)?;
    let u = param(&cur, "u");
    match act.as_str() {
        "back" => Some(Action::Back),
        "go" => Some(Action::Go(u)),
        "always" => Some(Action::Always(u)),
        "real" => {
            let o = param(&cur, "o");
            let known = BRANDS.iter().any(|(_, _, d)| d[0] == o) || GOV.iter().any(|(_, r)| !r.is_empty() && *r == o);
            known.then(|| Action::Real(format!("https://{o}/")))
        }
        _ => None,
    }
}

// ---------------- File tải về ----------------

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Risk {
    /// true: thẻ gợi ý bỏ file; false: chỉ hỏi lại cho chắc.
    pub high: bool,
    pub why: String,
}

const PROGRAMS: &[&str] = &["exe", "msi", "msix", "msixbundle", "appx", "appxbundle", "appinstaller"];
const SCRIPTS: &[&str] = &["bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "com", "scr", "pif", "cpl", "jar", "reg", "msc", "inf", "gadget", "application", "appref-ms", "settingcontent-ms", "msp", "sct", "chm"];
const LINKS: &[&str] = &["lnk", "url", "scf", "library-ms", "search-ms", "website"];
const DISKS: &[&str] = &["iso", "img", "vhd", "vhdx"];
const MACROS: &[&str] = &["docm", "dotm", "xlsm", "xltm", "xlam", "xll", "pptm", "potm", "ppsm", "ppam", "xlsb"];
/// Đuôi tài liệu, ảnh: đứng ngay trước đuôi chạy được là trò giả dạng ("hoa-don.pdf.exe").
const DOCS: &[&str] = &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "jpg", "jpeg", "png", "gif", "mp4", "mp3", "zip", "rar", "csv", "html", "htm"];

/// Ký tự ẩn đảo chiều chữ, dùng để giấu đuôi thật (tên hiện ra là "hoadonexe.pdf").
pub fn is_hidden_char(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}')
}

/// File này có cần hỏi trước khi giữ không. `from`: địa chỉ file; `page`: trang đang mở.
pub fn file_risk(name: &str, from: &str, page: &str) -> Option<Risk> {
    if !state().downloads.load(Ordering::Relaxed) {
        return None;
    }
    if state().enabled.load(Ordering::Relaxed) {
        for u in [from, page] {
            if verdict(u).is_some() {
                let s = site_of(u).unwrap_or_default();
                return Some(Risk { high: true, why: format!("Trang {s} đang bị cảnh báo lừa đảo hoặc mã độc") });
            }
        }
    }
    let hidden = name.chars().any(is_hidden_char);
    // Windows bỏ dấu chấm và dấu cách ở cuối tên file: "a.exe. " vẫn là a.exe.
    let clean: String = name.chars().filter(|c| !is_hidden_char(*c)).collect();
    let low = clean.trim_end_matches(['.', ' ']).to_lowercase();
    let mut parts = low.rsplit('.').map(str::trim);
    let ext = parts.next().unwrap_or("").to_string();
    if ext.len() == low.len() {
        return None;
    }
    let before = parts.next().unwrap_or("").to_string();
    let e = ext.as_str();
    let program = PROGRAMS.contains(&e);
    let script = SCRIPTS.contains(&e);
    let link = LINKS.contains(&e);
    let disk = DISKS.contains(&e);
    let mac = MACROS.contains(&e);
    if !(program || script || link || disk || mac) {
        return None;
    }
    let runs = program || script || link;
    let high = |why: String| Some(Risk { high: true, why });
    if hidden {
        return high(format!("Tên file có ký tự ẩn để giấu đuôi thật là .{ext}"));
    }
    if runs && DOCS.contains(&before.as_str()) {
        return high(format!("File giả dạng .{before}, đuôi thật là .{ext} nên mở ra là chạy chương trình"));
    }
    if script {
        return high(format!("File .{ext} chạy lệnh trên máy ngay khi mở"));
    }
    if link {
        return high(format!("File .{ext} là lối tắt, có thể chạy lệnh giấu bên trong"));
    }
    if disk {
        return Some(Risk { high: false, why: format!("File .{ext} là ổ đĩa ảo, có thể chứa chương trình bên trong") });
    }
    if mac {
        return high(format!("File .{ext} có thể chứa macro, tức là lệnh chạy khi bấm Bật nội dung trong Office"));
    }
    let plain_http = from.to_ascii_lowercase().starts_with("http://") && host(from).is_some_and(|h| !h.ends_with(".localhost"));
    if plain_http {
        return high("Chương trình tải qua kết nối không mã hoá, có thể bị đổi giữa đường".to_string());
    }
    Some(Risk { high: false, why: "Đây là chương trình, mở ra là chạy trên máy".to_string() })
}

// ---------------- Tải và lưu danh sách ----------------

fn parse_domains(text: &str) -> HashSet<String> {
    text.lines().filter_map(domain_line).map(|d| d.to_ascii_lowercase()).collect()
}

fn domain_line(l: &str) -> Option<&str> {
    let d = l.split('#').next().unwrap_or("").trim().trim_start_matches("*.");
    let ok = d.contains('.') && d.len() < 254 && d.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    ok.then_some(d)
}

/// Đọc danh sách theo dòng, không giữ cả file trong bộ nhớ.
fn read_hashes(r: impl Read) -> Result<Vec<u64>, String> {
    let mut v = Vec::with_capacity(300_000);
    let mut bad = 0usize;
    let mut popular = 0;
    let mut line = String::new();
    let mut r = BufReader::with_capacity(64 * 1024, r);
    loop {
        line.clear();
        if r.read_line(&mut line).map_err(|e| format!("tải dở dang: {e}"))? == 0 {
            break;
        }
        let t = line.trim();
        if t.is_empty() || t.starts_with(['#', '!']) {
            continue;
        }
        match domain_line(t) {
            Some(d) => {
                let d = d.to_ascii_lowercase();
                popular += never(&d) as usize;
                v.push(hash(&d));
            }
            None => bad += 1,
        }
    }
    if popular >= 3 || bad > v.len() / 100 + 5 || !list_range().contains(&v.len()) {
        return Err(format!("danh sách tải về không hợp lệ ({} tên miền, {bad} dòng lạ, {popular} trang lớn)", v.len()));
    }
    v.sort_unstable();
    v.dedup();
    v.shrink_to_fit();
    Ok(v)
}

fn dir(profile: &Path) -> PathBuf {
    profile.join("safety")
}

/// File lưu: một dòng JSON rồi các mã băm 8 byte. Có mã kiểm để phát hiện file hỏng.
fn save(profile: &Path, l: &Lists) -> std::io::Result<()> {
    let body: Vec<u8> = l.hashes.iter().flat_map(|h| h.to_le_bytes()).collect();
    let sha: String = Sha256::digest(&body).iter().map(|b| format!("{b:02x}")).collect();
    let mut out = serde_json::json!({ "v": 1, "updated": l.updated, "etag": l.etag, "sha": sha }).to_string().into_bytes();
    out.push(b'\n');
    out.extend(body);
    write_replace(&dir(profile).join("trang-xau.dat"), &out)
}

fn write_replace(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

fn read_saved(profile: &Path) -> Option<(Vec<u64>, u64, String)> {
    let b = std::fs::read(dir(profile).join("trang-xau.dat")).ok()?;
    let nl = b.iter().position(|c| *c == b'\n')?;
    let meta: serde_json::Value = serde_json::from_slice(&b[..nl]).ok()?;
    let body = &b[nl + 1..];
    let sha: String = Sha256::digest(body).iter().map(|b| format!("{b:02x}")).collect();
    if meta["v"] != 1 || meta["sha"] != sha.as_str() || body.len() % 8 != 0 {
        return None;
    }
    let v = body.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
    Some((v, meta["updated"].as_u64().unwrap_or(0), meta["etag"].as_str().unwrap_or("").to_string()))
}

/// Bài thử trỏ danh sách về máy chủ trên chính máy đó (chỉ khi chạy tự kiểm tra).
fn test_url() -> Option<String> {
    std::env::var_os("DESKWAY_SELFTEST")?;
    std::env::var("DESKWAY_SAFETY_URL").ok().filter(|u| !u.is_empty())
}

fn list_urls() -> Vec<String> {
    test_url().map(|u| vec![u]).unwrap_or_else(|| LIST_URLS.iter().map(|u| u.to_string()).collect())
}

fn list_range() -> std::ops::Range<usize> {
    if test_url().is_some() { 1..LIST_RANGE.end } else { LIST_RANGE }
}

fn agent(secs: u64) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build())
        .timeout_global(Some(Duration::from_secs(secs)))
        .http_status_as_error(false)
        .build()
        .into()
}

fn fetch(etag: &str) -> Result<Option<(Vec<u64>, String)>, String> {
    let agent = agent(120);
    let mut err = String::new();
    for u in list_urls() {
        let mut req = agent.get(&u);
        if !etag.is_empty() {
            req = req.header("If-None-Match", etag);
        }
        match req.call() {
            Ok(r) if r.status().as_u16() == 304 => return Ok(None),
            Ok(r) if r.status().as_u16() == 200 => {
                let tag = r.headers().get("etag").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                match read_hashes(r.into_body().into_reader()) {
                    Ok(v) => return Ok(Some((v, tag))),
                    Err(e) => err = e,
                }
            }
            Ok(r) => err = format!("máy chủ trả lời {}", r.status().as_u16()),
            Err(e) => err = format!("không kết nối được: {e}"),
        }
    }
    Err(err)
}

/// Danh sách Việt Nam nhỏ, lỗi thì vẫn còn bản kèm sẵn nên không báo lỗi riêng.
fn fetch_vn() -> Option<String> {
    if test_url().is_some() {
        return None;
    }
    let mut r = agent(30).get(VN_URL).call().ok().filter(|r| r.status().as_u16() == 200)?;
    r.body_mut().read_to_string().ok().filter(|t| good_vn(t))
}

fn good_vn(t: &str) -> bool {
    let d = parse_domains(t);
    VN_RANGE.contains(&d.len()) && !d.iter().any(|x| never(x))
}

/// Tải lại danh sách nếu quá một ngày (hoặc `force`). Lỗi thì giữ bản đang có và ghi lý do để hiện ở Cài đặt.
fn refresh(profile: &Path, force: bool) {
    let st = state();
    let etag = {
        let mut l = st.lists.write().unwrap();
        if !force && !l.hashes.is_empty() && now().saturating_sub(l.updated) < MAX_AGE {
            return;
        }
        l.busy = true;
        if l.hashes.is_empty() { String::new() } else { l.etag.clone() }
    };
    notify();
    let got = fetch(&etag);
    if let Some(t) = fetch_vn() {
        let _ = write_replace(&dir(profile).join("trang-gia-viet-nam.txt"), t.as_bytes());
        st.lists.write().unwrap().vn = parse_domains(&t);
    }
    {
        let mut l = st.lists.write().unwrap();
        l.busy = false;
        match got {
            Ok(new) => {
                if let Some((v, tag)) = new {
                    l.hashes = v;
                    l.etag = tag;
                }
                l.updated = now();
                l.error.clear();
                let _ = save(profile, &l);
            }
            Err(e) => l.error = e,
        }
    }
    notify();
}

fn notify() {
    crate::tasks::post_ui(|| crate::shell::defer(|sh| sh.refresh_blocked()));
}

/// Gọi một lần lúc khởi động: đọc bản đã lưu (vài mili giây), rồi cứ một ngày tải lại một lần ở nền.
pub fn start(profile: PathBuf) {
    let st = state();
    *st.loaded.0.lock().unwrap() = false;
    let _ = std::thread::Builder::new().name("safety-lists".into()).spawn(move || {
        let saved = read_saved(&profile);
        let vn = std::fs::read_to_string(dir(&profile).join("trang-gia-viet-nam.txt")).ok().filter(|t| good_vn(t));
        {
            let mut l = st.lists.write().unwrap();
            if let Some((h, updated, etag)) = saved {
                (l.hashes, l.updated, l.etag) = (h, updated, etag);
            }
            if let Some(t) = vn {
                l.vn = parse_domains(&t);
            }
        }
        *st.loaded.0.lock().unwrap() = true;
        st.loaded.1.notify_all();
        // Không tranh mạng và CPU với các trang đang mở lại.
        let test = test_url().is_some();
        let mut force = false;
        let mut wait = Duration::from_secs(if test { 1 } else { 15 });
        loop {
            {
                let g = st.wake.0.lock().unwrap();
                let (mut g, _) = st.wake.1.wait_timeout_while(g, wait, |w| !*w).unwrap();
                force |= std::mem::take(&mut *g);
            }
            if st.enabled.load(Ordering::Relaxed) {
                refresh(&profile, std::mem::take(&mut force));
            }
            wait = RETRY;
        }
    });
}

pub fn update_now() {
    let w = &state().wake;
    *w.0.lock().unwrap() = true;
    w.1.notify_all();
}

/// Trang đầu tiên mở lại có thể tới trước khi đọc xong danh sách: chờ tối đa 0,3 giây rồi thôi.
fn wait_loaded() {
    let l = &state().loaded;
    let g = l.0.lock().unwrap();
    if !*g {
        let _ = l.1.wait_timeout_while(g, Duration::from_millis(300), |ok| !*ok);
    }
}

/// Cho trang Cài đặt.
pub fn status() -> serde_json::Value {
    let l = state().lists.read().unwrap();
    serde_json::json!({ "count": l.hashes.len(), "vn": l.vn.len(), "updated": l.updated, "error": l.error, "busy": l.busy })
}

#[cfg(test)]
mod tests {
    #[test]
    fn public_phishing_test_pages_warn_but_not_the_whole_site() {
        assert!(public_test_page("https://testsafebrowsing.appspot.com/s/phishing.html"));
        assert!(public_test_page("https://www.amtso.org/check-desktop-phishing-page/"));
        assert!(!public_test_page("https://testsafebrowsing.appspot.com/"));
        assert!(!public_test_page("https://www.amtso.org/security-features-check/"));
        assert!(!public_test_page("https://testsafebrowsing.appspot.com.evil.test/s/phishing.html"));
    }

    use super::*;

    /// Danh sách dùng chung một trạng thái toàn cục nên các bài đụng tới nó chạy lần lượt.
    static LOCK: Mutex<()> = Mutex::new(());

    fn look(h: &str) -> Option<Why> {
        lookalike(h)
    }

    #[test]
    fn fake_vietnamese_names() {
        for h in ["vietcombank-priority.com", "vaytienvietcombank.online", "app-mbbank.top", "vietcombank.com.vn.xac-thuc.top", "sac0mbank-the.com", "bidv-smartbanking.cc", "giaohangtietkiem247.top"] {
            assert!(matches!(look(h), Some(Why::Lookalike(..))), "{h}");
        }
        for h in ["vneid.gov.vn-capnhat.cc", "dichvucong-gov-vn.com", "congthuegov.com", "bcavneid.com", "tcgplxgov.vn", "dichvuconghanhchinh.com", "www.gov.vn.tra-cuu.top"] {
            assert!(matches!(look(h), Some(Why::Government(_))), "{h}");
        }
        // Chữ Kirin: "vіetcombank.com".
        let puny = host("https://v\u{456}etcombank.com/").unwrap();
        assert!(matches!(look(&puny), Some(Why::Lookalike("Vietcombank", _))), "{puny}");
    }

    #[test]
    fn real_sites_pass() {
        for h in [
            "vietcombank.com.vn", "vcbdigibank.vietcombank.com.vn", "bidv.vn", "www.bidvestbank.co.za", "otpbank.hu", "www.cimbbank.com.ph", "vneid.gov.vn", "dichvucong.gov.vn",
            "thuedientu.gdt.gov.vn", "baochinhphu.vn", "tphcm.chinhphu.vn", "xaydungchinhsach.chinhphu.vn", "vietnampost.vn", "ebanking.hdbank.vn", "baohiemxahoidientu.vn", "govietnam.com", "vnexpress.net",
            "github.com", "shopee.vn", "hometax.go.kr", "gov.uk", "thodienmayxanh.com",
        ] {
            assert_eq!(look(h), None, "{h}");
        }
    }

    #[test]
    fn list_match_by_parent_and_guard() {
        let _g = LOCK.lock().unwrap();
        let mut v: Vec<u64> = ["xau.example", "facebook.com"].iter().map(|d| hash(d)).collect();
        v.sort_unstable();
        state().lists.write().unwrap().hashes = v;
        assert_eq!(verdict("https://a.b.xau.example/x?y"), Some(Why::List));
        assert_eq!(verdict("HTTPS://XAU.example./"), Some(Why::List));
        assert_eq!(verdict("https://khongxau.example/"), None);
        assert_eq!(verdict("https://m.facebook.com/"), None);
        assert_eq!(verdict("https://127.0.0.1/"), None);
        assert_eq!(verdict("deskway://settings"), None);
        assert_eq!(verdict("https://dang-nhap.bcavneid.com/"), Some(Why::Vietnam));
        assert!(block("https://xau.example/").is_some());
        allow_session("https://www.xau.example/abc");
        assert!(block("https://xau.example/").is_none());
        assert!(verdict("https://xau.example/").is_some());
        state().session_ok.write().unwrap().clear();
        state().lists.write().unwrap().hashes.clear();
    }

    #[test]
    fn broken_lists_are_rejected() {
        let many: String = (0..30_000).map(|i| format!("a{i}.example\n")).collect();
        assert_eq!(read_hashes(many.as_bytes()).unwrap().len(), 30_000);
        assert!(read_hashes("<!doctype html><p>lỗi 502</p>".as_bytes()).is_err());
        assert!(read_hashes("chi-mot.example\n".as_bytes()).is_err());
        assert!(read_hashes(format!("{many}google.com\nfacebook.com\nyoutube.com\n").as_bytes()).is_err());
        assert!(good_vn(VN_BUNDLED));
        assert!(!good_vn(&format!("{VN_BUNDLED}\nfacebook.com\n")));
    }

    #[test]
    fn saved_file_detects_damage() {
        let p = std::env::temp_dir().join(format!("dw-safety-{}", std::process::id()));
        let l = Lists { hashes: vec![1, 5, 9], vn: Default::default(), updated: 77, etag: "\"x\"".into(), error: String::new(), busy: false };
        save(&p, &l).unwrap();
        assert_eq!(read_saved(&p), Some((vec![1, 5, 9], 77, "\"x\"".to_string())));
        let f = dir(&p).join("trang-xau.dat");
        let mut b = std::fs::read(&f).unwrap();
        *b.last_mut().unwrap() ^= 1;
        std::fs::write(&f, &b).unwrap();
        assert_eq!(read_saved(&p), None);
        std::fs::write(&f, b"").unwrap();
        assert_eq!(read_saved(&p), None);
        let _ = std::fs::remove_dir_all(&p);
    }

    #[test]
    fn warning_page_actions_use_the_page_not_the_link() {
        let from = "file:///C:/Deskway/ui/blocked.html?u=https%3A%2F%2Fxau.example%2F%3Fa%3D1&k=nhai&o=vietcombank.com.vn";
        assert_eq!(original_of(from).as_deref(), Some("https://xau.example/?a=1"));
        let link = |a: &str| format!("file:///C:/Deskway/ui/blocked.html?act={a}&u=https://khac.example/");
        assert_eq!(action(&link("go"), from), Some(Action::Go("https://xau.example/?a=1".into())));
        assert_eq!(action(&link("real"), from), Some(Action::Real("https://vietcombank.com.vn/".into())));
        assert_eq!(action(&link("go"), "https://xau.example/"), None);
        assert_eq!(action(&link("real"), &from.replace("vietcombank.com.vn", "xau.example")), None);
        assert_eq!(original_of("https://a.example/ui/blocked.html?u=x"), None);
    }

    #[test]
    fn risky_files() {
        let _g = LOCK.lock().unwrap();
        let r = |n: &str| file_risk(n, "https://trang.example/tai", "https://trang.example/");
        for ok in ["bao-cao.pdf", "anh.jpg", "tai-lieu.docx", "nen.zip", "Desktalk-v2.3.13.apk", "khong-duoi", "phim.mp4"] {
            assert_eq!(r(ok), None, "{ok}");
        }
        assert!(!r("Deskway-Setup.exe").unwrap().high);
        assert!(!r("windows.iso").unwrap().high);
        for bad in ["hoa-don.pdf.exe", "hoa-don.pdf.EXE. ", "chay.bat", "anh.png.lnk", "luong.xlsm", "a\u{202E}fdp.exe"] {
            assert!(r(bad).unwrap().high, "{bad}");
        }
        assert!(file_risk("a.exe", "http://trang.example/a.exe", "").unwrap().high);
        assert!(file_risk("a.pdf", "https://bcavneid.com/a.pdf", "").unwrap().high);
    }

    /// Đo với danh sách thật: DESKWAY_TIF=/đường/dẫn cargo test --release --features dox real_safety -- --nocapture
    /// DESKWAY_SITES=file tên trang phổ biến (mỗi dòng một tên) để đếm cảnh báo nhầm.
    #[test]
    fn real_safety() {
        let Ok(f) = std::env::var("DESKWAY_TIF") else { return };
        let _g = LOCK.lock().unwrap();
        let rss = || std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split(' ').nth(1).and_then(|v| v.parse::<usize>().ok())).unwrap_or(0) * 4;
        let (a, t0) = (rss(), std::time::Instant::now());
        let v = read_hashes(std::fs::File::open(f).unwrap()).unwrap();
        println!("đọc {} tên miền trong {:?}, thêm {} KB, mảng {} KB", v.len(), t0.elapsed(), rss() - a, v.len() * 8 / 1024);
        let p = std::env::temp_dir().join("dw-safety-real");
        let l = Lists { hashes: v, vn: Default::default(), updated: 1, etag: String::new(), error: String::new(), busy: false };
        save(&p, &l).unwrap();
        let t1 = std::time::Instant::now();
        let (v, _, _) = read_saved(&p).unwrap();
        println!("mở lại bản đã lưu: {:?}", t1.elapsed());
        state().lists.write().unwrap().hashes = v;
        let sites = std::fs::read_to_string(std::env::var("DESKWAY_SITES").unwrap()).unwrap();
        let (mut n, mut list, mut like, mut vn_n, mut vn) = (0, 0, vec![], 0, vec![]);
        let t2 = std::time::Instant::now();
        for s in sites.lines() {
            n += 1;
            let w = verdict(&format!("https://{s}/"));
            vn_n += s.ends_with(".vn") as u32;
            if w.is_some() && s.ends_with(".vn") { vn.push(s); }
            match w {
                Some(Why::List) => list += 1,
                Some(_) => like.push(s),
                None => {}
            }
        }
        println!("{n} trang phổ biến: mỗi lần kiểm {:?}; theo danh sách {list}; theo tên nhái {}: {like:?}; .vn {vn_n}, bị cảnh báo {vn:?}", t2.elapsed() / n, like.len());
        state().lists.write().unwrap().hashes.clear();
    }
}
