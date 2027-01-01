//! Các handler CEF: tab nội dung, thanh bên, cửa sổ, popup, chặn quảng cáo.

use crate::i18n::{format as trf, tr};
use crate::model::TabId;
use crate::shell::{defer, ui_url};
use crate::tasks::{opt, s};
use cef::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock};

// ---------------- Đếm trình duyệt để thoát đúng lúc ----------------

static BROWSERS: AtomicI32 = AtomicI32::new(0);
/// Trình duyệt của các tab (không phải popup): đóng chúng không được đóng cả cửa sổ.
static TAB_BROWSERS: OnceLock<Mutex<std::collections::HashSet<i32>>> = OnceLock::new();

pub fn tab_browsers() -> &'static Mutex<std::collections::HashSet<i32>> {
    TAB_BROWSERS.get_or_init(|| Mutex::new(Default::default()))
}
/// Tab đang ở chế độ ẩn phần tử: chỉ nhận lệnh zap từ các tab này.
static ZAPPING: OnceLock<Mutex<std::collections::HashSet<i32>>> = OnceLock::new();

pub fn zapping() -> &'static Mutex<std::collections::HashSet<i32>> {
    ZAPPING.get_or_init(|| Mutex::new(Default::default()))
}

// ---------------- Liên kết từ tab ghim ra trang khác: mở bằng Glance (như Zen) ----------------

/// Trình duyệt đang sống của các tab ghim → tên miền chính của trang đang mở. Vỏ cập nhật mỗi lần đẩy
/// trạng thái; để trống khi tắt "Mở liên kết từ tab ghim trong Glance".
static PINNED_SITES: OnceLock<Mutex<HashMap<i32, String>>> = OnceLock::new();

pub fn set_pinned_sites(m: HashMap<i32, String>) {
    if let Ok(mut g) = PINNED_SITES.get_or_init(Default::default).lock() {
        *g = m;
    }
}

/// Điều hướng này có phải cú bấm liên kết trong tab ghim ra một trang khác không. Chỉ GET, có cử chỉ người dùng,
/// không phải chuyển hướng: gõ địa chỉ, Lùi/Tiến, gửi biểu mẫu và chuyển hướng của trang đi đường cũ.
fn pinned_link_to_other_site(pinned_site: Option<&str>, url: &str, gesture: bool, redirect: bool, method: &str) -> bool {
    let Some(site) = pinned_site else { return false };
    if !gesture || redirect || !method.eq_ignore_ascii_case("GET") || !(url.starts_with("http://") || url.starts_with("https://")) {
        return false;
    }
    let to = crate::shell::site_of(&crate::model::host_of(url));
    !to.is_empty() && !site.is_empty() && to != site
}

// ---------------- Tin từ script Deskway trên trang (dw-page) ----------------

/// Cập nhật cấu hình cho trang khi tải hay khi người dùng đổi công tắc/ghi trace.
pub fn send_page_config(f: &Frame) {
    if f.is_main() == 0 { return; }
    let url = s(&f.url());
    let settings = crate::settings_global();
    let cosm = crate::blocker::enabled()
        && (url.starts_with("http://") || url.starts_with("https://"))
        && !crate::blocker::is_allowed_site(&crate::model::host_of(&url))
        && std::env::var_os("DESKWAY_COSM_OFF").is_none();
    let cfg = serde_json::json!({ "cosm": cosm as u8, "glance": settings.glance_key,
        "history_swipe": settings.history_swipe, "swipe_trace": crate::trace_input::on() }).to_string();
    if let Some(mut msg) = process_message_create(Some(&CefString::from(crate::app::MSG_CONFIG))) {
        if let Some(a) = msg.argument_list() {
            a.set_string(0, Some(&CefString::from(cfg.as_str())));
        }
        f.send_process_message(ProcessId::RENDERER, Some(&mut msg));
    }
}

/// Tin đã đọc và kiểm tra, từ hàm native `send` trong closure của script khởi đầu (xem app.rs).
/// Trang không gọi được hàm đó, nên tin tới đây là của Deskway, không phải trang giả qua console.
#[derive(Debug, PartialEq)]
enum PageMsg {
    Dcl,
    Cosm { c: Vec<String>, i: Vec<String> },
    Pip(bool),
    NewPw,
    Glance(String),
    GlanceOut,
    HistorySwipe { back: bool },
    HistorySwipeTrace { reason: String, count: i32, small: i32, x: i32, y: i32 },
    LoginSave { u: String, p: String },
    Login,
    Live(bool),
    Video(bool),
    Media { frame: String, on: bool },
    Zap { sel: String, done: bool },
    /// Vị trí cuộn lúc trang bị ẩn (rời tab): để tab ngủ rồi dậy cuộn lại đúng chỗ.
    Scroll(i32),
    Translate(crate::shell::translate::PageEvent),
}

/// Đọc một tin dw-page. Khung con chỉ được báo âm thanh đang phát; các loại khác phải từ khung chính.
/// `glance_key` là phím xem nhanh đang đặt ("alt", "ctrl", hoặc khác thì tắt xem nhanh bằng phím đó).
fn parse_page_msg(kind: &str, payload: &str, main_frame: bool, glance_key: &str) -> Option<PageMsg> {
    if !main_frame && kind != "media" {
        return None;
    }
    Some(match kind {
        "dcl" => PageMsg::Dcl,
        "translate" => PageMsg::Translate(crate::shell::translate::PageEvent::parse(payload)?),
        "scroll" => PageMsg::Scroll(payload.trim().parse::<i64>().ok()?.clamp(0, 50_000_000) as i32),
        "cosm" => {
            #[derive(serde::Deserialize)]
            struct Cosm {
                #[serde(default)]
                c: Vec<String>,
                #[serde(default)]
                i: Vec<String>,
            }
            let v: Cosm = serde_json::from_str(payload).ok()?;
            PageMsg::Cosm { c: v.c.into_iter().take(4000).collect(), i: v.i.into_iter().take(1500).collect() }
        }
        "pip" => PageMsg::Pip(payload == "1"),
        "newpw" => PageMsg::NewPw,
        "glance" => {
            let (key, url) = payload.split_once('\n')?;
            if key != glance_key || !(url.starts_with("http://") || url.starts_with("https://")) {
                return None;
            }
            PageMsg::Glance(url.to_string())
        }
        "glance-out" => PageMsg::GlanceOut,
        "history-swipe" => PageMsg::HistorySwipe { back: match payload {
            "back" => true, "forward" => false, _ => return None,
        } },
        "history-swipe-trace" => {
            if payload.len() > 96 { return None; }
            let mut a = payload.split(',');
            let reason = a.next()?;
            if !matches!(reason, "cancel" | "claimed" | "disabled" | "short" | "commit" |
                "control" | "contain" | "scrollable" | "mode" | "reversed" | "vertical") { return None; }
            let mut num = || a.next()?.parse::<i32>().ok().filter(|n| (-100_000..=100_000).contains(n));
            let (count, small, x, y) = (num()?, num()?, num()?, num()?);
            if a.next().is_some() || small < 0 || count < small || y < 0 { return None; }
            PageMsg::HistorySwipeTrace { reason: reason.into(), count, small, x, y }
        },
        "loginsave" => {
            let v: serde_json::Value = serde_json::from_str(payload).ok()?;
            let u = v.get("u").and_then(|x| x.as_str()).unwrap_or("").chars().take(200).collect();
            let p = v.get("p").and_then(|x| x.as_str()).unwrap_or("").chars().take(500).collect::<String>();
            if p.is_empty() {
                return None;
            }
            PageMsg::LoginSave { u, p }
        }
        "login" => PageMsg::Login,
        "live" => PageMsg::Live(payload == "1"),
        "video" => PageMsg::Video(payload == "1"),
        "media" => {
            let (frame, on) = payload.split_once(':')?;
            PageMsg::Media { frame: frame.chars().take(12).collect(), on: on == "1" }
        }
        "zap" => {
            let v: serde_json::Value = serde_json::from_str(payload).ok()?;
            if v.get("done").is_some() {
                PageMsg::Zap { sel: String::new(), done: true }
            } else {
                let sel = v.get("sel").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                // Không bao giờ ẩn cả trang: từ chối selector khớp html, body, head hay rỗng.
                let bare = sel.to_ascii_lowercase();
                if sel.is_empty() || matches!(bare.as_str(), "html" | "body" | "head") {
                    return None;
                }
                PageMsg::Zap { sel, done: false }
            }
        }
        _ => return None,
    })
}

/// Xem nhanh tối đa một lần mỗi giây cho mỗi tab (lớp chặn thứ hai, sau isTrusted ở script).
fn glance_allowed(last: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    last.map(|t| now.duration_since(t) >= std::time::Duration::from_secs(1)).unwrap_or(true)
}

static LAST_GLANCE: OnceLock<Mutex<HashMap<i32, std::time::Instant>>> = OnceLock::new();

#[cfg(test)]
mod page_msg_tests {
    use super::{glance_allowed, parse_page_msg, pinned_link_to_other_site, PageMsg};

    #[test]
    fn tin_la_bi_bo() {
        assert_eq!(parse_page_msg("khong-co", "x", true, "alt"), None);
        assert_eq!(parse_page_msg("scroll", "2500", true, "alt"), Some(PageMsg::Scroll(2500)));
        assert_eq!(parse_page_msg("scroll", "-5", true, "alt"), Some(PageMsg::Scroll(0)));
        assert_eq!(parse_page_msg("scroll", "abc", true, "alt"), None);
        assert_eq!(parse_page_msg("scroll", "10", false, "alt"), None);
        assert_eq!(parse_page_msg("", "", true, "alt"), None);
        assert_eq!(parse_page_msg("loginsave", "khong-phai-json", true, "alt"), None);
        assert_eq!(parse_page_msg("loginsave", "{\"u\":\"a\",\"p\":\"\"}", true, "alt"), None);
    }

    #[test]
    fn khung_con_chi_duoc_bao_media() {
        assert_eq!(
            parse_page_msg("media", "abc:1", false, "alt"),
            Some(PageMsg::Media { frame: "abc".into(), on: true })
        );
        for kind in ["dcl", "glance", "login", "loginsave", "live", "video", "pip", "zap", "cosm", "newpw"] {
            assert_eq!(parse_page_msg(kind, "alt\nhttps://example.com/", false, "alt"), None, "{kind}");
        }
    }

    #[test]
    fn zap_tu_choi_selector_ca_trang() {
        for sel in ["body", "html", "head", "BODY", " body ", ""] {
            let payload = format!("{{\"sel\":{sel:?}}}");
            assert_eq!(parse_page_msg("zap", &payload, true, "alt"), None, "{sel}");
        }
        assert_eq!(
            parse_page_msg("zap", "{\"sel\":\"div.quang-cao\"}", true, "alt"),
            Some(PageMsg::Zap { sel: "div.quang-cao".into(), done: false })
        );
        assert_eq!(
            parse_page_msg("zap", "{\"done\":1}", true, "alt"),
            Some(PageMsg::Zap { sel: String::new(), done: true })
        );
    }

    #[test]
    fn glance_dung_phim_va_http() {
        assert_eq!(
            parse_page_msg("glance", "alt\nhttps://example.com/", true, "alt"),
            Some(PageMsg::Glance("https://example.com/".into()))
        );
        assert_eq!(parse_page_msg("glance", "ctrl\nhttps://example.com/", true, "alt"), None);
        assert_eq!(parse_page_msg("glance", "alt\nfile:///etc/passwd", true, "alt"), None);
        assert_eq!(parse_page_msg("glance", "alt\nhttps://example.com/", true, "shift"), None);
    }

    #[test]
    fn pinned_tab_links_to_other_sites_go_to_glance() {
        let g = |site: Option<&str>, url: &str, gesture: bool, redirect: bool, method: &str| pinned_link_to_other_site(site, url, gesture, redirect, method);
        assert!(g(Some("example.com"), "https://www.iana.org/help/example-domains", true, false, "GET"));
        assert!(!g(Some("example.com"), "https://sub.example.com/x", true, false, "GET"));
        assert!(!g(None, "https://www.iana.org/", true, false, "GET"));
        assert!(!g(Some("example.com"), "https://www.iana.org/", false, false, "GET"));
        assert!(!g(Some("example.com"), "https://www.iana.org/", true, true, "GET"));
        assert!(!g(Some("example.com"), "https://www.iana.org/", true, false, "POST"));
        assert!(!g(Some("example.com"), "deskway://settings", true, false, "GET"));
    }

    #[test]
    fn history_swipe_only_main_and_known_direction() {
        assert_eq!(parse_page_msg("history-swipe", "back", true, "alt"), Some(PageMsg::HistorySwipe { back: true }));
        assert_eq!(parse_page_msg("history-swipe", "forward", true, "alt"), Some(PageMsg::HistorySwipe { back: false }));
        assert_eq!(parse_page_msg("history-swipe", "back", false, "alt"), None);
        assert_eq!(parse_page_msg("history-swipe", "other", true, "alt"), None);
    }
    #[test]
    fn history_swipe_trace_only_bounded_numbers_and_known_reason() {
        assert_eq!(parse_page_msg("history-swipe-trace", "short,3,2,-48,4", true, "alt"),
            Some(PageMsg::HistorySwipeTrace { reason:"short".into(), count:3, small:2, x:-48, y:4 }));
        for bad in ["unknown,3,2,-48,4","commit,1,2,-48,4","commit,3,2,-48,-4",
            "commit,3,2,100001,4","commit,3,2,-48,4 extra","commit,3,2,-48,4,1",
            "https://example.com,3,2,-48,4"] {
            assert_eq!(parse_page_msg("history-swipe-trace", bad, true, "alt"), None);
        }
        assert_eq!(parse_page_msg("history-swipe-trace", "commit,3,2,-48,4", false, "alt"), None);
    }


    #[test]
    fn glance_toi_da_mot_lan_moi_giay() {
        let t0 = std::time::Instant::now();
        assert!(glance_allowed(None, t0));
        assert!(!glance_allowed(Some(t0), t0 + std::time::Duration::from_millis(500)));
        assert!(glance_allowed(Some(t0), t0 + std::time::Duration::from_secs(1)));
    }
}

static WINDOW_GONE: AtomicBool = AtomicBool::new(false);
/// Cửa sổ chính đang đóng: để CEF tự đóng mọi tab như bình thường.
static APP_CLOSING: AtomicBool = AtomicBool::new(false);

pub fn window_destroyed() {
    WINDOW_GONE.store(true, Ordering::SeqCst);
    if BROWSERS.load(Ordering::SeqCst) <= 0 {
        quit_message_loop();
    }
}

/// Tìm ô đăng nhập trên trang (cả khi trang vẽ ô muộn bằng JavaScript) rồi báo cho Deskway một lần.
/// Deskway tự lấy địa chỉ khung chính để tìm mật khẩu và chỉ điền khi người dùng bấm Điền trên thẻ của Deskway
/// (không qua hàm nào trang thay được).
/// Xem nhanh bằng Alt+bấm hoặc Ctrl+bấm (Shift+bấm đi đường mở cửa sổ mới của Chromium).
pub(crate) const GLANCE_JS: &str = "document.addEventListener('click',e=>{if(!e.isTrusted||e.button!==0||e.shiftKey)return;\
const k=e.altKey&&!e.ctrlKey?'alt':(e.ctrlKey&&!e.altKey?'ctrl':'');if(!k)return;const a=e.target&&e.target.closest&&e.target.closest('a[href]');if(!a)return;\
const h=a.href;if(!/^https?:/i.test(h))return;let cfg={};try{cfg=JSON.parse(send('config','')||'{}');}catch(_){}if(cfg.glance!==k)return;e.preventDefault();e.stopImmediatePropagation();send('glance',k+'\\n'+h);},true);\
document.addEventListener('mousedown',e=>{if(e.isTrusted&&e.target&&e.target.id==='__dwGlanceDim')send('glance-out','');},true);";

pub(crate) const LOGIN_JS: &str = "(()=>{let sent=false;\
const vis=e=>e&&!e.disabled&&e.offsetParent!==null&&e.getClientRects().length>0;\
const pw=()=>[...document.querySelectorAll('input[type=password]')].filter(vis);\
const users=()=>[...document.querySelectorAll('input[autocomplete~=username],input[type=email],input[name*=user i],input[name*=login i],input[name*=email i],input[id*=user i],input[id*=email i]')].filter(e=>vis(e)&&e.type!=='password'&&e.type!=='hidden');\
const check=()=>{if(!askedNew)for(const t of pw())askNew(t,false);if(sent)return;if(pw().length||users().length){sent=true;send('login','');}};\
const set=(e,v)=>{if(!e||e.value)return;const d=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value');d.set.call(e,v);\
e.dispatchEvent(new Event('input',{bubbles:true}));e.dispatchEvent(new Event('change',{bubbles:true}));};\
let capT=0;const cap=()=>{const now=Date.now();if(now-capT<3000)return;const box=pw().find(e=>e.value);if(!box)return;const all=[...document.querySelectorAll('input')].filter(e=>vis(e)&&['text','email','tel',''].includes(e.type)&&e.value);const user=all.filter(e=>e.compareDocumentPosition(box)&Node.DOCUMENT_POSITION_FOLLOWING).pop()||all[0];capT=now;send('loginsave',JSON.stringify({u:user?user.value:'',p:box.value}));};let askedNew=false;const isNew=(t,typed)=>{if(!t||t.type!=='password'||t.value||!vis(t))return false;const ac=(t.getAttribute('autocomplete')||'').toLowerCase();if(ac.includes('current-password'))return false;if(ac.includes('new-password'))return true;const f=t.form;if(!f)return false;if(pw().filter(x=>x.form===f).length>=2)return true;return typed&&/đăng ký|sign ?up|register|create (an )?account|tạo tài khoản/i.test(((f.innerText||'')+' '+(f.action||'')).slice(0,4000));};const askNew=(t,typed)=>{if(!askedNew&&isNew(t,typed)){askedNew=true;send('newpw','');}};document.addEventListener('focusin',e=>askNew(e.target,true),true);document.addEventListener('submit',cap,true);document.addEventListener('click',e=>{const t=e.target&&e.target.closest&&e.target.closest('button,input[type=submit],input[type=image],[role=button]');if(t)cap();},true);document.addEventListener('keydown',e=>{if(e.key==='Enter'&&e.target&&e.target.type==='password')cap();},true);const start=()=>{check();if(sent)return;const mo=new MutationObserver(()=>{check();if(sent)mo.disconnect();});\
mo.observe(document.documentElement,{childList:true,subtree:true,attributes:true,attributeFilter:['type','style','class']});\
setTimeout(()=>mo.disconnect(),15000);};\
if(document.readyState==='loading')addEventListener('DOMContentLoaded',start);else start();})();";

/// Rời tab (trang bị ẩn): báo vị trí cuộn, để tab ngủ rồi dậy thì cuộn lại đúng chỗ.
pub(crate) const SCROLL_JS: &str = "addEventListener('visibilitychange',()=>{if(document.visibilityState==='hidden')send('scroll',String(Math.round(scrollY)));});";
pub(crate) const DCL_JS: &str = "(()=>{const f=()=>send('dcl','');if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',f,{once:true});else f();})();";

/// Thu gọn khung quảng cáo đã chặn: báo Deskway các class, id trên trang (Deskway trả CSS ẩn theo bộ lọc chung),
/// và thu khung quảng cáo đã trống (không chữ, không ảnh, chỉ còn khoảng trắng chừa chỗ) để tin bài nằm lên trên.
/// Chỉ đọc tên class, id; không đọc nội dung trang. Ngừng theo dõi sau 40 giây để không tốn máy.
pub(crate) const COSM_JS: &str = "(()=>{const sc=new Set(),si=new Set();let t=0,n=0,tries=0;\
const scan=()=>{t=0;const c=[],i=[];for(const e of document.querySelectorAll('[class],[id]')){if(e.id&&!si.has(e.id)&&e.id.length<80){si.add(e.id);i.push(e.id);}\
for(const k of e.classList){if(!sc.has(k)&&k.length<80){sc.add(k);c.push(k);}}}\
if(c.length||i.length)send('cosm',JSON.stringify({c:c.slice(0,4000),i:i.slice(0,1500)}));collapse();};\
const AD=/(^|[-_ ])(ads?|adv|advert\\w*|qc|quangcao|banner[-_]?ads?|sponsor\\w*|dfp|gpt)([-_ ]|$|\\d)/i;\
const empty=(e)=>{if(e.innerText&&e.innerText.trim().length>2)return false;for(const m of e.querySelectorAll('img,video,canvas,svg,picture')){const r=m.getBoundingClientRect();if(r.width>20&&r.height>20&&(m.tagName!=='IMG'||m.naturalWidth>1))return false;}return true;};\
const collapse=()=>{for(const e of document.querySelectorAll('div,aside,section,ins,figure')){const id=(e.id||'')+' '+(typeof e.className==='string'?e.className:'');\
if(!AD.test(id)||e.__dwC)continue;const r=e.getBoundingClientRect();if(r.height<24||r.height>900)continue;if(empty(e)){e.__dwC=1;e.style.setProperty('display','none','important');}}};\
const go=()=>{let cfg=null;try{cfg=JSON.parse(send('config','')||'null');}catch(e){}if(!cfg||cfg.cosm!==1){if(!cfg&&tries++<8)setTimeout(go,400);return;}scan();setTimeout(scan,2500);setTimeout(scan,7000);const o=new MutationObserver(()=>{if(!t&&n<40){n++;t=setTimeout(scan,900);}});\
o.observe(document.documentElement,{childList:true,subtree:true});setTimeout(()=>o.disconnect(),40000);};\
if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',go,{once:true});else go();})();";

pub(crate) const MEDIA_JS: &str = "(()=>{const id=Math.random().toString(36).slice(2,8);let last=false;\
const check=()=>{const on=[...document.querySelectorAll('video,audio')].some(m=>!m.paused&&!m.ended&&!m.muted&&m.volume>0);\
if(on!==last){last=on;send('media',id+':'+(on?1:0));}};\
for(const e of ['playing','pause','ended','volumechange','emptied'])document.addEventListener(e,check,true);\
addEventListener('pagehide',()=>{if(last)send('media',id+':0');});\
let vlast=false;const vcheck=()=>{if(window.top!==window)return;const on=[...document.querySelectorAll('video')].some(v=>!v.paused&&!v.ended&&v.readyState>2);\
if(on!==vlast){vlast=on;send('video',on?'1':'0');}};\
for(const e of ['playing','pause','ended','emptied'])document.addEventListener(e,vcheck,true);\
document.addEventListener('enterpictureinpicture',()=>{if(window.top===window)send('pip','1');},true);\
document.addEventListener('leavepictureinpicture',()=>{if(window.top===window)send('pip','0');},true);})();";

pub fn browser_count() -> i32 {
    BROWSERS.load(Ordering::SeqCst)
}

pub(crate) fn translation_host_opened() {
    BROWSERS.fetch_add(1, Ordering::SeqCst);
}

pub(crate) fn browser_closed() {
    let left = BROWSERS.fetch_sub(1, Ordering::SeqCst) - 1;
    if left <= 0 && WINDOW_GONE.load(Ordering::SeqCst) {
        quit_message_loop();
    }
}

// ---------------- Đếm quảng cáo bị chặn theo trình duyệt ----------------

static BLOCKED: OnceLock<Mutex<HashMap<i32, u32>>> = OnceLock::new();
static FLUSH_PENDING: AtomicBool = AtomicBool::new(false);

fn blocked_map() -> &'static Mutex<HashMap<i32, u32>> {
    BLOCKED.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn reset_blocked(browser_id: i32) {
    blocked_map().lock().unwrap().remove(&browser_id);
}

pub fn blocked_for(browser_id: i32) -> u32 {
    blocked_map().lock().unwrap().get(&browser_id).copied().unwrap_or(0)
}

fn count_block(browser_id: i32) {
    *blocked_map().lock().unwrap().entry(browser_id).or_insert(0) += 1;
    // Gộp nhiều lần chặn thành một lần cập nhật giao diện (tối đa 4 lần/giây).
    if !FLUSH_PENDING.swap(true, Ordering::AcqRel) {
        crate::tasks::post_ui_delayed(250, || {
            FLUSH_PENDING.store(false, Ordering::Release);
            defer(|sh| sh.refresh_blocked());
        });
    }
}

// ---------------- Chặn quảng cáo: chạy trên luồng IO ----------------

wrap_resource_request_handler! {
    pub struct AdblockResourceHandler;

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let (Some(browser), Some(request)) = (browser, request) else {
                return ReturnValue::CONTINUE;
            };
            let kind_raw: cef::sys::cef_resource_type_t = request.resource_type().into();
            let kind = crate::blocker::request_type(kind_raw as i32);
            if kind == "document" {
                return ReturnValue::CONTINUE;
            }
            let url = s(&request.url());
            let mut source = browser.main_frame().map(|f| s(&f.url())).unwrap_or_default();
            if source.is_empty() {
                source = s(&request.referrer_url());
            }
            if crate::blocker::should_block(&url, &source, kind) {
                count_block(browser.identifier());
                return ReturnValue::CANCEL;
            }
            ReturnValue::CONTINUE
        }
    }
}

// ---------------- Luật ##+js(...): chèn script vào đầu trang HTML ----------------
//
// Script phải chạy trước mọi script của trang (vd. đặt `adblock` trước khi vnexpress.net kiểm tra).
// Tiến trình render chạy trong sandbox, không đọc được bộ lọc, nên chèn thẳng vào HTML khi tải,
// và chỉ gắn bộ lọc cho trang có luật như vậy. Trang có CSP chặn script nội tuyến sẽ bỏ qua nó.

struct InjectState {
    inj: crate::scriptlets::Injector,
    out: std::collections::VecDeque<u8>,
}

wrap_response_filter! {
    struct ScriptletFilter {
        st: std::sync::Arc<Mutex<InjectState>>,
    }

    impl ResponseFilter {
        fn init_filter(&self) -> ::std::os::raw::c_int { 1 }

        fn filter(
            &self,
            data_in: Option<&mut Vec<u8>>,
            data_in_read: Option<&mut usize>,
            data_out: Option<&mut Vec<u8>>,
            data_out_written: Option<&mut usize>,
        ) -> ResponseFilterStatus {
            let mut st = self.st.lock().unwrap();
            let st = &mut *st;
            let ended = data_in.is_none();
            if let Some(input) = data_in {
                if let Some(r) = data_in_read { *r = input.len(); }
                st.inj.push(Some(input), &mut st.out);
            } else {
                st.inj.push(None, &mut st.out);
            }
            let mut written = 0;
            if let Some(out) = data_out {
                let n = out.len().min(st.out.len());
                for (slot, b) in out.iter_mut().zip(st.out.drain(..n)) { *slot = b; }
                written = n;
            }
            if let Some(w) = data_out_written { *w = written; }
            if ended && st.out.is_empty() && !st.inj.holding() {
                ResponseFilterStatus::DONE
            } else {
                ResponseFilterStatus::NEED_MORE_DATA
            }
        }
    }
}

wrap_resource_request_handler! {
    pub struct ScriptletNavHandler;

    impl ResourceRequestHandler {
        // Mặc định của cef-rs là huỷ (RV_CANCEL): phải nói rõ cho điều hướng đi tiếp.
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            ReturnValue::CONTINUE
        }

        fn resource_response_filter(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            response: Option<&mut Response>,
        ) -> Option<ResponseFilter> {
            let (Some(request), Some(response)) = (request, response) else { return None };
            let kind: cef::sys::cef_resource_type_t = request.resource_type().into();
            if kind as i32 != 0 {
                return None;
            }
            let mime = s(&response.mime_type()).to_ascii_lowercase();
            if mime != "text/html" || !(200..300).contains(&response.status()) {
                return None;
            }
            let url = s(&request.url());
            // Chỉ trang có luật ##+js(...): trang khác không đi qua bộ lọc này.
            let js = crate::blocker::injected_script(&url)?;
            let charset = s(&response.charset()).to_ascii_lowercase();
            if charset.contains("utf-16") || charset.contains("utf-32") {
                return None;
            }
            // Trang chặn script nội tuyến bằng CSP thì script chèn vào cũng không chạy: để nguyên trang.
            let csp = s(&response.header_by_name(Some(&CefString::from("Content-Security-Policy"))));
            if crate::blocker::csp_skip(&csp) {
                return None;
            }
            if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                eprintln!("[deskway-scriptlet] chèn {} byte vào {}", js.len(), crate::model::host_of(&url));
            }
            let st = InjectState { inj: crate::scriptlets::Injector::new(&js, !charset.is_empty()), out: Default::default() };
            Some(ScriptletFilter::new(std::sync::Arc::new(Mutex::new(st))))
        }
    }
}

fn adblock_handler() -> ResourceRequestHandler {
    AdblockResourceHandler::new()
}

// ---------------- Client cho tab nội dung ----------------

// CEF dùng kiểu sự kiện native khác nhau; chỉ đọc KeyEvent đã chuẩn hoá.
#[cfg(windows)]
type PaneOsKeyEvent = cef::sys::MSG;
#[cfg(target_os = "linux")]
type PaneOsKeyEvent = cef::sys::XEvent;

wrap_keyboard_handler! {
    struct PaneKeys;
    impl KeyboardHandler {
        fn on_pre_key_event(&self, browser: Option<&mut Browser>, event: Option<&KeyEvent>,
            _os_event: Option<&mut PaneOsKeyEvent>, _is_keyboard_shortcut: Option<&mut i32>) -> i32 {
            let (Some(browser), Some(event)) = (browser, event) else { return 0 };
            crate::shell::pane_keyboard_event(browser.identifier(), event) as i32
        }
    }
}


wrap_client! {
    pub struct TabClient {
        display: DisplayHandler,
        life: LifeSpanHandler,
        load: LoadHandler,
        request: RequestHandler,
        download: DownloadHandler,
        permission: PermissionHandler,
        find: FindHandler,
        menu: ContextMenuHandler,
        drag: DragHandler,
    }

    impl Client {
        fn keyboard_handler(&self) -> Option<KeyboardHandler> { Some(PaneKeys::new()) }
        fn drag_handler(&self) -> Option<DragHandler> { Some(self.drag.clone()) }
        fn context_menu_handler(&self) -> Option<ContextMenuHandler> { Some(self.menu.clone()) }
        fn display_handler(&self) -> Option<DisplayHandler> { Some(self.display.clone()) }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(self.life.clone()) }
        fn load_handler(&self) -> Option<LoadHandler> { Some(self.load.clone()) }
        fn request_handler(&self) -> Option<RequestHandler> { Some(self.request.clone()) }
        fn download_handler(&self) -> Option<DownloadHandler> { Some(self.download.clone()) }
        fn permission_handler(&self) -> Option<PermissionHandler> { Some(self.permission.clone()) }
        fn find_handler(&self) -> Option<FindHandler> { Some(self.find.clone()) }

        // Tiến trình render của tab trả lời số RAM riêng của nó (xem cold::MSG_MEM).
        fn on_process_message_received(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            source_process: ProcessId,
            message: Option<&mut ProcessMessage>,
        ) -> ::std::os::raw::c_int {
            let Some(msg) = message else { return 0 };
            // Tin từ script Deskway trên trang: chỉ hàm native trong closure mới gửi được (xem app.rs).
            if source_process == ProcessId::RENDERER && s(&msg.name()) == crate::app::MSG_PAGE {
                let (Some(b), Some(a)) = (browser, msg.argument_list()) else { return 1 };
                let id = b.identifier();
                let main_frame = frame.map(|f| f.is_main() != 0).unwrap_or(false);
                let glance_key = crate::settings_global().glance_key;
                let Some(parsed) = parse_page_msg(&s(&a.string(0)), &s(&a.string(1)), main_frame, &glance_key) else {
                    return 1;
                };
                // Địa chỉ luôn lấy từ khung chính của trình duyệt, không lấy từ lời trang.
                let main_url = b.main_frame().map(|f| s(&f.url())).unwrap_or_default();
                match parsed {
                    PageMsg::Dcl => defer(move |sh| sh.on_main_dcl(id)),
                    PageMsg::Translate(event) => defer(move |sh| sh.translation_event(id, event)),
                    PageMsg::Cosm { c, i } => {
                        // Trang báo class, id của nó: trả CSS ẩn khung quảng cáo theo bộ lọc chung.
                        if let (Some(css), Some(f)) = (crate::blocker::generic_css(&main_url, &c, &i), b.main_frame()) {
                            let js = format!(
                                "(()=>{{try{{const s=new CSSStyleSheet();s.replaceSync({css});document.adoptedStyleSheets=[...document.adoptedStyleSheets,s];}}catch(e){{}}}})();",
                                css = serde_json::to_string(&css).unwrap_or_default()
                            );
                            f.execute_java_script(Some(&CefString::from(js.as_str())), Some(&CefString::from("deskway://adblock-gen")), 0);
                        }
                    }
                    PageMsg::Pip(on) => defer(move |sh| sh.on_pip(id, on)),
                    PageMsg::Scroll(y) => defer(move |sh| sh.on_scroll(id, main_url, y)),
                    PageMsg::NewPw => {
                        if crate::vault::can_fill(&main_url) {
                            defer(move |sh| sh.on_new_password_field(id, main_url));
                        }
                    }
                    PageMsg::Glance(url) => {
                        let now = std::time::Instant::now();
                        let mut last = LAST_GLANCE.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap();
                        if glance_allowed(last.get(&id).copied(), now) {
                            last.insert(id, now);
                            defer(move |sh| sh.open_peek_from(id, url));
                        }
                    }
                    PageMsg::GlanceOut => defer(move |sh| sh.on_glance_out(id)),
                    PageMsg::HistorySwipe { back } => defer(move |sh| sh.on_history_swipe(id, main_url, back)),
                    PageMsg::HistorySwipeTrace { reason, count, small, x, y } => {
                        // Chỉ mã lý do và số đo cử chỉ; không log URL hoặc dữ liệu trang.
                        if crate::trace_input::on() {
                            crate::trace_input::note(&format!("swipe render reason={reason} count={count} small={small} dx={x} dy={y}"));
                        }
                    },
                    PageMsg::LoginSave { u, p } => {
                        // Người dùng vừa gửi ô đăng nhập: hỏi có lưu mật khẩu không. Không ghi ra nhật ký.
                        if crate::vault::can_fill(&main_url) {
                            defer(move |sh| sh.on_login_submit(id, main_url, u, p));
                        }
                    }
                    PageMsg::Login => {
                        if crate::vault::can_fill(&main_url) {
                            defer(move |sh| sh.on_login_form(id, main_url));
                        }
                    }
                    PageMsg::Live(on) => defer(move |sh| sh.on_live(id, on)),
                    PageMsg::Video(on) => defer(move |sh| sh.on_video(id, on)),
                    PageMsg::Media { frame, on } => defer(move |sh| sh.on_media(id, frame, on)),
                    PageMsg::Zap { sel, done } => {
                        // Chỉ nhận khi tab đang ở chế độ ẩn phần tử do người dùng bật.
                        if zapping().lock().unwrap().contains(&id) {
                            let host = crate::model::host_of(&main_url);
                            defer(move |sh| sh.on_zap(id, host, sel, done));
                        }
                    }
                }
                return 1;
            }
            if source_process == ProcessId::RENDERER && s(&msg.name()) == crate::cold::MSG_TRIM_REPLY {
                if let (Ok(dir), Some(a)) = (std::env::var("DESKWAY_SELFTEST"), msg.argument_list()) {
                    let _ = std::fs::write(
                        std::path::Path::new(&dir).join(format!("trim-{}.txt", a.int(0))),
                        format!("ok={} truoc={} MB sau={} MB", a.int(1) != 0, a.int(2), a.int(3)),
                    );
                }
                return 1;
            }
            if source_process != ProcessId::RENDERER || s(&msg.name()) != crate::cold::MSG_MEM_REPLY {
                return 0;
            }
            let bid = browser.map(|b| b.identifier()).unwrap_or(-1);
            let (pid, mb) = msg.argument_list().map(|a| (a.int(0), a.int(1))).unwrap_or((0, 0));
            if pid > 0 {
                defer(move |sh| sh.on_mem(bid, pid, mb.max(0) as u32));
            }
            1
        }
    }
}

pub fn tab_client() -> Client {
    TabClient::new(
        TabDisplay::new(),
        TabLife::new(),
        TabLoad::new(),
        TabRequest::new(adblock_handler()),
        TabDownload::new(),
        TabPermission::new(),
        TabFind::new(),
        TabMenu::new(),
        TabDrag::new(),
    )
}

/// Đang kéo một tab từ thanh bên (kéo vào trang để chia màn hình): trang không được nhận cú thả.
pub static TAB_DRAGGING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

wrap_drag_handler! {
    struct TabDrag;

    impl DragHandler {
        // Tab kéo từ thanh bên đi qua trang: từ chối cho trang nhận (không mở địa chỉ của tab, không đưa gì cho trang).
        // Deskway tự xem con trỏ ở đâu để chia màn hình (shell::drag_tick).
        fn on_drag_enter(
            &self,
            _browser: Option<&mut Browser>,
            _drag_data: Option<&mut DragData>,
            _mask: DragOperationsMask,
        ) -> ::std::os::raw::c_int {
            TAB_DRAGGING.load(std::sync::atomic::Ordering::Relaxed) as i32
        }
    }
}

// ---------------- Menu chuột phải trên trang ----------------

/// Những gì người dùng bấm chuột phải vào, giữ lại để xử lý lệnh trong menu.
#[derive(Debug, Clone, Default)]
pub struct MenuTarget {
    pub link: String,
    pub link_text: String,
    pub src: String,
    pub is_image: bool,
    pub is_media: bool,
    pub selection: String,
    pub page: String,
    pub x: i32,
    pub y: i32,
}

fn menu_targets() -> &'static Mutex<HashMap<i32, MenuTarget>> {
    static M: OnceLock<Mutex<HashMap<i32, MenuTarget>>> = OnceLock::new();
    M.get_or_init(|| Mutex::new(HashMap::new()))
}

pub mod menu_id {
    pub const OPEN_TAB: i32 = 26501;
    pub const OPEN_BG: i32 = 26502;
    pub const OPEN_SPLIT: i32 = 26503;
    pub const PEEK: i32 = 26504;
    pub const COPY_LINK: i32 = 26505;
    pub const SAVE_LINK: i32 = 26506;
    pub const OPEN_IMAGE: i32 = 26510;
    pub const SAVE_IMAGE: i32 = 26511;
    pub const COPY_IMAGE_URL: i32 = 26512;
    pub const PIP: i32 = 26513;
    pub const SEARCH: i32 = 26520;
    pub const TRANSLATE_TEXT: i32 = 26521;
    pub const OPEN_TEXT_URL: i32 = 26522;
    pub const SEARCH_GLANCE: i32 = 26523;
    pub const COPY_PAGE_URL: i32 = 26530;
    pub const TRANSLATE_PAGE: i32 = 26531;
    pub const ZAP: i32 = 26532;
    pub const INSPECT: i32 = 26533;
    pub const ADBLOCK: i32 = 26534;
    pub const VIEW_SOURCE: i32 = 26535;
    pub const PIN: i32 = 26536;
    pub const SPLIT_PAGE: i32 = 26537;
    pub const BOOKMARK: i32 = 26538;
    pub const SCREENSHOT: i32 = 26539;
    pub const READER: i32 = 26540;
}

fn short(t: &str, n: usize) -> String {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > n { format!("{}…", t.chars().take(n).collect::<String>()) } else { t }
}

wrap_context_menu_handler! {
    struct TabMenu;

    impl ContextMenuHandler {
        fn on_before_context_menu(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
        ) {
            let (Some(b), Some(p), Some(m)) = (browser, params, model) else { return };
            use menu_id::*;
            let flags = cef::sys::cef_context_menu_type_flags_t::from(p.type_flags()).0 as u32;
            const LINK: u32 = 1 << 2;
            const SELECTION: u32 = 1 << 4;
            const EDITABLE: u32 = 1 << 5;
            let media = p.media_type();
            let t = MenuTarget {
                link: if flags & LINK != 0 { s(&p.link_url()) } else { String::new() },
                link_text: String::new(),
                src: s(&p.source_url()),
                is_image: media == ContextMenuMediaType::IMAGE,
                is_media: media == ContextMenuMediaType::VIDEO || media == ContextMenuMediaType::AUDIO,
                selection: if flags & SELECTION != 0 { s(&p.selection_text()) } else { String::new() },
                page: s(&p.page_url()),
                x: p.xcoord(),
                y: p.ycoord(),
            };
            let add = |id: i32, label: &str| { m.add_item(id, Some(&CefString::from(label))); };
            let builtin = |id: cef::sys::cef_menu_id_t| id as i32;
            if flags & EDITABLE != 0 {
                // Ô nhập liệu: giữ menu sẵn có (hoàn tác, cắt, chép, dán, chọn hết, gợi ý chính tả).
                if !t.selection.is_empty() {
                    m.add_separator();
                    add(SEARCH, &trf("Tìm “{selection}”", &[("selection", &short(&t.selection, 24))]));
                }
                menu_targets().lock().unwrap().insert(b.identifier(), t);
                return;
            }
            m.clear();
            if !t.link.is_empty() {
                add(OPEN_TAB, tr("Mở liên kết trong tab mới"));
                add(OPEN_BG, tr("Mở trong tab nền"));
                add(OPEN_SPLIT, tr("Mở bên cạnh (chia đôi)"));
                add(PEEK, tr("Xem nhanh"));
                m.add_separator();
                add(COPY_LINK, tr("Chép địa chỉ liên kết"));
                add(SAVE_LINK, tr("Tải liên kết về máy"));
                m.add_separator();
            }
            if t.is_image && !t.src.is_empty() {
                add(OPEN_IMAGE, tr("Mở ảnh trong tab mới"));
                add(SAVE_IMAGE, tr("Lưu ảnh về máy"));
                add(COPY_IMAGE_URL, tr("Chép địa chỉ ảnh"));
                m.add_separator();
            }
            if t.is_media {
                add(PIP, tr("Xem trong cửa sổ nổi"));
                if t.src.starts_with("http") {
                    add(SAVE_IMAGE, tr("Tải về máy"));
                }
                m.add_separator();
            }
            if !t.selection.is_empty() {
                m.add_item(builtin(cef::sys::cef_menu_id_t::MENU_ID_COPY), Some(&CefString::from(tr("Chép"))));
                let sel = t.selection.trim();
                if !sel.contains(' ') && (sel.starts_with("http://") || sel.starts_with("https://") || (sel.contains('.') && !sel.ends_with('.'))) {
                    add(OPEN_TEXT_URL, &trf("Mở {url}", &[("url", &short(sel, 28))]));
                }
                add(SEARCH, &trf("Tìm “{selection}”", &[("selection", &short(&t.selection, 24))]));
                add(SEARCH_GLANCE, tr("Tìm xem nhanh (Glance)"));
                add(TRANSLATE_TEXT, tr("Dịch đoạn này"));
                m.add_separator();
            }
            if t.link.is_empty() && !t.is_image && t.selection.is_empty() {
                m.add_item(builtin(cef::sys::cef_menu_id_t::MENU_ID_BACK), Some(&CefString::from(tr("Lùi"))));
                m.add_item(builtin(cef::sys::cef_menu_id_t::MENU_ID_FORWARD), Some(&CefString::from(tr("Tiến"))));
                m.add_item(builtin(cef::sys::cef_menu_id_t::MENU_ID_RELOAD), Some(&CefString::from(tr("Tải lại"))));
                m.set_enabled(builtin(cef::sys::cef_menu_id_t::MENU_ID_BACK), b.can_go_back());
                m.set_enabled(builtin(cef::sys::cef_menu_id_t::MENU_ID_FORWARD), b.can_go_forward());
                m.add_separator();
                add(COPY_PAGE_URL, tr("Chép địa chỉ trang"));
                add(TRANSLATE_PAGE, tr("Dịch trang sang tiếng Việt"));
                add(SPLIT_PAGE, tr("Chia đôi với tab này"));
                add(PIN, tr("Ghim tab"));
                if t.page.starts_with("http") {
                    add(BOOKMARK, tr("Thêm hoặc bỏ dấu trang"));
                }
                m.add_item(builtin(cef::sys::cef_menu_id_t::MENU_ID_PRINT), Some(&CefString::from(tr("In…"))));
                add(SCREENSHOT, tr("Chụp màn hình trang"));
                if t.page.starts_with("http") {
                    add(READER, tr("Chế độ đọc"));
                }
                m.add_separator();
                add(ZAP, tr("Ẩn phần tử trên trang…"));
                add(ADBLOCK, if crate::blocker::is_allowed_site(&crate::model::host_of(&t.page)) { tr("Bật lại chặn quảng cáo ở trang này") } else { tr("Tắt chặn quảng cáo ở trang này") });
                add(VIEW_SOURCE, tr("Xem mã nguồn"));
            }
            add(INSPECT, tr("Kiểm tra phần tử"));
            // Bỏ vạch ngăn thừa ở cuối.
            while m.count() > 0 && m.type_at(m.count() - 1) == MenuItemType::SEPARATOR {
                m.remove_at(m.count() - 1);
            }
            menu_targets().lock().unwrap().insert(b.identifier(), t);
        }

        fn on_context_menu_command(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _params: Option<&mut ContextMenuParams>,
            command_id: ::std::os::raw::c_int,
            _event_flags: EventFlags,
        ) -> ::std::os::raw::c_int {
            let Some(b) = browser else { return 0 };
            if !(26500..26600).contains(&command_id) {
                return 0;
            }
            let id = b.identifier();
            let t = menu_targets().lock().unwrap().get(&id).cloned().unwrap_or_default();
            defer(move |sh| sh.on_page_menu(id, command_id, t));
            1
        }
    }
}

// ---------------- Tải xuống ----------------

use std::path::{Path, PathBuf};

/// Đọc lại mỗi khi cần, vì người dùng có thể chuyển thư mục Tải xuống của hệ thống.
pub fn system_download_dir() -> Option<PathBuf> {
    dirs::download_dir().or_else(|| dirs::home_dir().map(|p| p.join("Downloads")))
}

/// Kiểm tra thật quyền ghi (ACL, ổ rút ra...), không chỉ dựa vào cờ readonly.
fn check_directory_writable(dir: &std::path::Path) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind, Write};
    use std::sync::atomic::AtomicU64;
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if !dir.is_absolute() || !dir.is_dir() {
        return Err(Error::new(ErrorKind::NotFound, "download directory unavailable"));
    }
    for _ in 0..16 {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let probe = dir.join(format!(".deskway-write-check-{}-{n}", std::process::id()));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe) {
            Ok(mut f) => {
                let written = f.write_all(b"1");
                drop(f);
                let removed = std::fs::remove_file(probe);
                return written.and(removed);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(Error::new(ErrorKind::AlreadyExists, "could not check download directory"))
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
enum FolderHealth {
    #[default]
    Unknown,
    Ready,
    Missing,
    Unwritable,
}

#[derive(Default)]
struct FolderState {
    path: Option<PathBuf>,
    health: FolderHealth,
    warned: bool,
}

impl FolderState {
    fn use_path(&mut self, dir: &Path) {
        if self.path.as_deref() != Some(dir) {
            *self = Self { path: Some(dir.to_path_buf()), ..Self::default() };
        }
    }

    fn remember_check(&mut self, dir: &Path, writable: bool) {
        self.use_path(dir);
        self.health = if writable { FolderHealth::Ready }
            else if dir.is_dir() { FolderHealth::Unwritable } else { FolderHealth::Missing };
        if writable { self.warned = false; }
    }

    /// Lượt thường chỉ kiểm còn thư mục. Chỉ thử ghi một lần lúc dùng lần đầu
    /// (kể cả lần đầu sau khi ổ đĩa được cắm lại). ACL lỗi đã biết giữ trạng thái
    /// đến khi người dùng chọn lại thư mục hoặc thư mục mất rồi xuất hiện lại.
    fn available(&mut self, dir: &Path, check: impl FnOnce(&Path) -> bool) -> bool {
        self.use_path(dir);
        if !dir.is_absolute() || !dir.is_dir() {
            self.health = FolderHealth::Missing;
            return false;
        }
        if matches!(self.health, FolderHealth::Unknown | FolderHealth::Missing) {
            self.remember_check(dir, check(dir));
        }
        self.health == FolderHealth::Ready
    }

    fn warn_once(&mut self) -> bool {
        if self.warned { return false; }
        self.warned = true;
        true
    }

    fn unavailable(&mut self, dir: &Path) -> bool {
        self.use_path(dir);
        if !dir.is_absolute() || !dir.is_dir() { self.health = FolderHealth::Missing; }
        matches!(self.health, FolderHealth::Missing | FolderHealth::Unwritable)
    }
}

#[derive(Default)]
struct DownloadFolders {
    custom: FolderState,
    system: FolderState,
}

fn folders() -> &'static Mutex<DownloadFolders> {
    static FOLDERS: OnceLock<Mutex<DownloadFolders>> = OnceLock::new();
    FOLDERS.get_or_init(|| Mutex::new(DownloadFolders::default()))
}

fn can_write(dir: &Path) -> bool { check_directory_writable(dir).is_ok() }

/// Chỉ sau khi picker đã kiểm tra thành công mới ghi đè lựa chọn cũ.
pub fn remember_download_directory(path: Option<&Path>) {
    let mut f = folders().lock().unwrap();
    f.custom = FolderState::default();
    if let Some(dir) = path { f.custom.remember_check(dir, true); }
}

pub fn download_dir_unavailable(st: &crate::settings::Settings) -> bool {
    st.download_dir.as_deref().is_some_and(|dir| folders().lock().unwrap().custom.unavailable(dir))
}

/// Không tạo lại thư mục riêng đã biến mất (ví dụ USB). Chỉ thư mục mặc định hệ thống
/// mới được tạo nếu cần. Không giữ khóa khi gọi Shell/CEF.
fn choose_download_dir(
    state: &mut DownloadFolders,
    custom: Option<&Path>,
    default: Option<&Path>,
    check: impl Fn(&Path) -> bool,
) -> std::io::Result<(PathBuf, bool)> {
    if let Some(dir) = custom {
        if state.custom.available(dir, &check) { return Ok((dir.to_path_buf(), false)); }
    } else {
        state.custom = FolderState::default();
    }
    let dir = default.filter(|p| p.is_absolute()).ok_or_else(||
        std::io::Error::new(std::io::ErrorKind::NotFound, "system download directory unavailable"))?;
    // Nếu thư mục hệ thống bị mất, tạo lại theo mặc định và chỉ thử ghi lần đầu dùng lại.
    state.system.use_path(dir);
    if !dir.is_dir() {
        state.system.health = FolderHealth::Missing;
        std::fs::create_dir_all(dir)?;
    }
    if !state.system.available(dir, &check) {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "system download directory unavailable"));
    }
    Ok((dir.to_path_buf(), custom.is_some() && state.custom.warn_once()))
}

/// Dùng chung cho file thường, file được giữ và ảnh chụp. Không sửa lựa chọn đã lưu:
/// khi ổ đĩa được cắm lại, người dùng có thể tiếp tục lưu vào thư mục đó.
pub fn download_directory(st: &crate::settings::Settings) -> Option<PathBuf> {
    let default = system_download_dir();
    let result = choose_download_dir(&mut folders().lock().unwrap(), st.download_dir.as_deref(), default.as_deref(), can_write);
    match result {
        Ok((dir, warn)) => {
            if warn {
                defer(|sh| sh.toast(tr("Không dùng được thư mục đã chọn. Lưu vào Tải xuống của hệ thống.")));
            }
            Some(dir)
        }
        Err(_) => {
            defer(|sh| sh.toast(tr("Không ghi được vào thư mục Tải xuống.")));
            None
        }
    }
}

// Chỉ kiểm tra ghi lại khi một lượt tải thực sự lỗi ở thư mục được quản lý.
// Không đổi đường dẫn trong Cài đặt; lượt tải sau sẽ dùng dự phòng nếu cần.
fn recheck_failed_directory(dir: &Path) {
    let st = crate::settings_global();
    let system = system_download_dir();
    let mut f = folders().lock().unwrap();
    if st.download_dir.as_deref() == Some(dir) {
        f.custom.remember_check(dir, can_write(dir));
    } else if system.as_deref() == Some(dir) {
        f.system.remember_check(dir, can_write(dir));
    }
}

/// Tên do mạng cung cấp: giữ trong đúng thư mục được chọn, bỏ tên thiết bị dành riêng của Windows.
fn clean_download_name(name: &str) -> String {
    let clean: String = name.chars()
        .filter(|c| !crate::safety::is_hidden_char(*c))
        .map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c })
        .collect();
    let clean = clean.trim().trim_end_matches(['.', ' ']);
    if clean.is_empty() {
        return "tai-xuong".into();
    }
    let stem = clean.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"));
    let name = if reserved { format!("_{clean}") } else { clean.to_string() };
    shorten_download_name(&name)
}

/// Tên quá dài (NTFS tối đa 255 đơn vị UTF-16, đường dẫn đầy đủ còn ngắn hơn) làm lượt tải hỏng im lặng.
/// Cắt phần tên ở ranh giới ký tự, giữ đuôi ngắn, chừa chỗ cho " (9999)".
const MAX_NAME_UNITS: usize = 150;
fn shorten_download_name(name: &str) -> String {
    let units = |s: &str| s.encode_utf16().count();
    if units(name) <= MAX_NAME_UNITS {
        return name.to_string();
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 && units(&name[i..]) <= 16 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    let room = MAX_NAME_UNITS - units(ext);
    let mut out = String::new();
    for c in stem.chars() {
        if units(&out) + c.len_utf16() > room { break; }
        out.push(c);
    }
    let out = out.trim_end().trim_end_matches(['.', ' ']);
    let out = if out.is_empty() { "tai-xuong" } else { out };
    format!("{out}{ext}")
}

// Giữ cả tên gợi ý và đường dẫn CEF báo khi Save As đã chọn tên khác.
#[derive(Clone)]
struct ReservedDownload {
    suggested: PathBuf,
    actual: Option<PathBuf>,
}

#[derive(Default)]
struct DownloadNames(HashMap<u32, ReservedDownload>);

fn same_download_path(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    { a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase() }
    #[cfg(not(windows))]
    { a == b }
}

impl DownloadNames {
    fn occupied(&self, path: &Path) -> bool {
        self.0.values().any(|r| same_download_path(&r.suggested, path)
            || r.actual.as_deref().is_some_and(|p| same_download_path(p, path)))
    }

    fn reserve(&mut self, id: u32, dir: &Path, name: &str) -> std::io::Result<PathBuf> {
        if let Some(r) = self.0.get(&id) { return Ok(r.suggested.clone()); }
        let path = unique_download_path(dir, name, |p| self.occupied(p))?;
        self.0.insert(id, ReservedDownload { suggested: path.clone(), actual: None });
        Ok(path)
    }

    /// Giữ tên đến khi CEF báo hoàn thành/huỷ/lỗi; dù người dùng chưa chọn Save As.
    fn update(&mut self, id: u32, actual: &Path, terminal: bool) -> Option<PathBuf> {
        let Some(r) = self.0.get_mut(&id) else { return None };
        if actual.is_absolute() { r.actual = Some(actual.to_path_buf()); }
        if !terminal { return None; }
        let r = self.0.remove(&id)?;
        Some(r.actual.unwrap_or(r.suggested))
    }
}

fn download_names() -> &'static Mutex<DownloadNames> {
    static NAMES: OnceLock<Mutex<DownloadNames>> = OnceLock::new();
    NAMES.get_or_init(|| Mutex::new(DownloadNames::default()))
}

/// Đặt tên file không trùng đĩa hoặc tên đã giữ trong RAM, trong đúng thư mục.
/// Tính cả liên kết bị đứt để không ghi đè.
fn unique_download_path(dir: &Path, name: &str, reserved: impl Fn(&Path) -> bool) -> std::io::Result<PathBuf> {
    let clean = clean_download_name(name);
    let p = Path::new(&clean);
    let stem = p.file_stem().map(|s| s.to_string_lossy()).unwrap_or_default();
    let ext = p.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
    for n in 0..10_000 {
        let path = if n == 0 { dir.join(&clean) } else { dir.join(format!("{stem} ({n}){ext}")) };
        if reserved(&path) { continue; }
        match std::fs::symlink_metadata(&path) {
            Ok(_) => continue,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(path),
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "download name unavailable"))
}

/// Chỉ gọi sau khi đã qua cảnh báo file nguy hiểm. CEF tự hiện hộp Save As và huỷ
/// lượt tải nếu người dùng đóng hộp thoại; không tự chọn hộ người dùng.
pub fn continue_download(id: u32, name: &str, cb: &BeforeDownloadCallback) {
    let st = crate::settings_global();
    let Some(dir) = download_directory(&st) else { return };
    let result = download_names().lock().unwrap().reserve(id, &dir, name);
    let Ok(path) = result else {
        recheck_failed_directory(&dir);
        defer(|sh| sh.toast(tr("Không đặt được tên file tải xuống.")));
        return;
    };
    // Chỉ hồ sơ tự thử: ghi pha gọi CEF, không ghi tên/đường dẫn/URL.
    let diag = std::env::var_os("DESKWAY_SELFTEST").is_some();
    if diag {
        eprintln!("[deskway-download-test] id={id} continue ask={} ms={}", st.download_ask,
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
    }
    cb.cont(Some(&CefString::from(path.to_string_lossy().as_ref())), i32::from(st.download_ask));
    if diag { eprintln!("[deskway-download-test] id={id} returned"); }
}

wrap_run_file_dialog_callback! {
    struct DownloadFolderPicker;

    impl RunFileDialogCallback {
        fn on_file_dialog_dismissed(&self, file_paths: Option<&mut CefStringList>) {
            let Some(paths) = file_paths else { return };
            // Wrapper nhận danh sách mượn từ CEF. IntoIterator đọc bằng API crate;
            // mem::take chuyển wrapper (không giải phóng danh sách do CEF sở hữu).
            let Some(path) = std::mem::take(paths).into_iter().next().map(PathBuf::from) else { return };
            if check_directory_writable(&path).is_err() {
                defer(|sh| sh.toast(tr("Không ghi được vào thư mục này. Hãy chọn thư mục khác.")));
                return;
            }
            defer(move |sh| sh.set_download_directory(Some(path)));
        }
    }
}

/// Hộp native, được gọi ở lượt sau trên luồng UI CEF, từ BrowserHost của chính tab Cài đặt.
pub fn pick_download_directory(host: &BrowserHost, st: &crate::settings::Settings) {
    if !crate::tasks::on_ui() { return; }
    let initial = st.download_dir.as_ref().filter(|p| p.is_dir()).cloned().or_else(system_download_dir);
    let initial = initial.map(|p| CefString::from(p.to_string_lossy().as_ref()));
    let mut cb = DownloadFolderPicker::new();
    // CEF nhận danh sách kiểu tệp rỗng (không truyền con trỏ null).
    let mut filters = CefStringList::new();
    host.run_file_dialog(FileDialogMode::OPEN_FOLDER,
        Some(&CefString::from(tr("Chọn thư mục tải xuống"))), initial.as_ref(), Some(&mut filters), Some(&mut cb));
}

#[cfg(test)]
mod download_path_tests {
    use super::*;

    #[test]
    fn long_names_are_shortened_on_char_boundaries_keeping_extension() {
        let long = format!("{}.pdf", "ế".repeat(300));
        let short = clean_download_name(&long);
        assert!(short.encode_utf16().count() <= MAX_NAME_UNITS);
        assert!(short.ends_with(".pdf"));
        assert!(short.starts_with("ếế"));
        let ascii = "a".repeat(300);
        assert_eq!(clean_download_name(&ascii).len(), MAX_NAME_UNITS);
        assert_eq!(clean_download_name("bao-cao.pdf"), "bao-cao.pdf");
        let odd = format!("{}.{}", "b".repeat(200), "x".repeat(40));
        assert!(clean_download_name(&odd).encode_utf16().count() <= MAX_NAME_UNITS);
    }
    use std::path::PathBuf;

    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!("deskway-download-test-{}-{}", std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            std::fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
    }

    #[test]
    fn custom_directory_and_system_default() {
        let root = TestDir::new();
        let custom = root.0.join("Đã chọn");
        let default = root.0.join("Downloads");
        let mut state = DownloadFolders::default();
        std::fs::create_dir(&custom).unwrap();
        assert_eq!(choose_download_dir(&mut state, Some(&custom), Some(&default), can_write).unwrap(), (custom.clone(), false));
        assert!(!default.exists());
        assert_eq!(choose_download_dir(&mut state, None, Some(&default), can_write).unwrap(), (default.clone(), false));
        assert_eq!(std::fs::read_dir(&custom).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(&default).unwrap().count(), 0);
    }

    #[test]
    fn missing_or_invalid_custom_uses_default_without_recreating_custom() {
        let root = TestDir::new();
        let custom = root.0.join("USB");
        let default = root.0.join("Downloads");
        let mut state = DownloadFolders::default();
        assert_eq!(choose_download_dir(&mut state, Some(&custom), Some(&default), can_write).unwrap(), (default.clone(), true));
        assert!(!custom.exists());
        // Không phải thư mục, không thể ghi file vào trong: cũng phải quay về mặc định.
        std::fs::write(&custom, b"file").unwrap();
        assert_eq!(choose_download_dir(&mut state, Some(&custom), Some(&default), can_write).unwrap(), (default.clone(), false));
        assert_eq!(std::fs::read(&custom).unwrap(), b"file");
        assert!(choose_download_dir(&mut state, Some(&custom), None, can_write).is_err());
        assert!(choose_download_dir(&mut state, None, Some(&custom), can_write).is_err());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn readonly_custom_uses_default() {
        use std::os::unix::fs::PermissionsExt;
        let root = TestDir::new();
        let custom = root.0.join("Read only");
        let default = root.0.join("Downloads");
        let mut state = DownloadFolders::default();
        std::fs::create_dir(&custom).unwrap();
        std::fs::set_permissions(&custom, std::fs::Permissions::from_mode(0o500)).unwrap();
        let choice = choose_download_dir(&mut state, Some(&custom), Some(&default), can_write).unwrap();
        std::fs::set_permissions(&custom, std::fs::Permissions::from_mode(0o700)).unwrap();
        // Chạy với root có thể vẫn ghi được dù mode chỉ đọc.
        if unsafe { libc::geteuid() } != 0 {
            assert_eq!(choice, (default, true));
        }
    }

    #[test]
    fn duplicate_names_and_server_path_are_safe() {
        let root = TestDir::new();
        let p = &root.0;
        std::fs::write(p.join("Tài liệu.pdf"), b"first").unwrap();
        std::fs::write(p.join("Tài liệu (1).pdf"), b"second").unwrap();
        assert_eq!(unique_download_path(p, "Tài liệu.pdf", |_| false).unwrap(), p.join("Tài liệu (2).pdf"));
        assert_eq!(std::fs::read(p.join("Tài liệu.pdf")).unwrap(), b"first");
        assert_eq!(unique_download_path(p, "..", |_| false).unwrap(), p.join("tai-xuong"));
        assert_eq!(unique_download_path(p, r"..\sample.txt", |_| false).unwrap().parent(), Some(p.as_path()));
        assert_eq!(unique_download_path(p, "CON.txt", |_| false).unwrap(), p.join("_CON.txt"));
        assert_eq!(unique_download_path(p, "test.txt. ", |_| false).unwrap(), p.join("test.txt"));
    }

    #[test]
    fn fallback_warning_once_until_folder_is_usable_again_and_probe_only_on_first_use() {
        use std::cell::Cell;
        let root = TestDir::new();
        let custom = root.0.join("USB");
        let default = root.0.join("Downloads");
        let mut state = DownloadFolders::default();
        let probes = Cell::new(0);
        let check = |_: &Path| { probes.set(probes.get() + 1); true };
        // Lần đầu thiếu USB: thử thư mục hệ thống một lần, toast một lần.
        assert_eq!(choose_download_dir(&mut state, Some(&custom), Some(&default), check).unwrap(), (default.clone(), true));
        assert!(state.custom.unavailable(&custom));
        assert_eq!(choose_download_dir(&mut state, Some(&custom), Some(&default), check).unwrap(), (default.clone(), false));
        assert_eq!(probes.get(), 1);
        // Cắm lại: chỉ thử ghi lần đầu, không ghi lại ở lượt thường.
        std::fs::create_dir(&custom).unwrap();
        for _ in 0..3 {
            assert_eq!(choose_download_dir(&mut state, Some(&custom), Some(&default), check).unwrap(), (custom.clone(), false));
            assert!(!state.custom.unavailable(&custom));
        }
        assert_eq!(probes.get(), 2);
        // Mất lần nữa thì báo đúng một lần nữa.
        std::fs::remove_dir(&custom).unwrap();
        assert_eq!(choose_download_dir(&mut state, Some(&custom), Some(&default), check).unwrap(), (default.clone(), true));
        assert_eq!(choose_download_dir(&mut state, Some(&custom), Some(&default), check).unwrap(), (default.clone(), false));
        assert_eq!(probes.get(), 2);
    }

    #[test]
    fn failed_folder_cached_until_reselected_without_spamming_probes() {
        let root = TestDir::new();
        let custom = root.0.join("Custom");
        let default = root.0.join("Downloads");
        std::fs::create_dir(&custom).unwrap();
        let mut state = DownloadFolders::default();
        let check = |p: &Path| p != custom;
        assert_eq!(choose_download_dir(&mut state, Some(&custom), Some(&default), check).unwrap(), (default.clone(), true));
        assert!(state.custom.unavailable(&custom));
        assert_eq!(choose_download_dir(&mut state, Some(&custom), Some(&default), |_| panic!("no repeat probe")).unwrap(), (default.clone(), false));
        // Chọn lại thành công (hoặc kiểm lại sau một lượt tải bị lỗi và quyền đã phục hồi).
        state.custom.remember_check(&custom, true);
        assert_eq!(choose_download_dir(&mut state, Some(&custom), Some(&default), |_| panic!("already checked")).unwrap(), (custom.clone(), false));
    }

    #[test]
    fn concurrent_downloads_reserve_and_release_each_name() {
        let root = TestDir::new();
        let p = &root.0;
        let mut names = DownloadNames::default();
        assert_eq!(names.reserve(1, p, "test.pdf").unwrap(), p.join("test.pdf"));
        assert_eq!(names.reserve(2, p, "test.pdf").unwrap(), p.join("test (1).pdf"));
        assert!(!p.join("test.pdf").exists()); // không tạo tệp giữ chỗ trên đĩa
        names.update(2, &p.join("chosen.pdf"), false);
        assert_eq!(names.reserve(3, p, "chosen.pdf").unwrap(), p.join("chosen (1).pdf"));
        assert_eq!(names.update(1, Path::new(""), true), Some(p.join("test.pdf")));
        assert_eq!(names.update(1, Path::new(""), true), None);
        assert_eq!(names.reserve(4, p, "test.pdf").unwrap(), p.join("test.pdf"));
        // Hoàn thành: giải phóng RAM, nhưng file đã có trên đĩa vẫn tránh ghi đè.
        std::fs::write(p.join("test.pdf"), b"done").unwrap();
        names.update(4, &p.join("test.pdf"), true);
        assert_eq!(names.reserve(5, p, "test.pdf").unwrap(), p.join("test (2).pdf"));
        names.update(2, Path::new(""), true);
        assert_eq!(names.reserve(6, p, "test.pdf").unwrap(), p.join("test (1).pdf"));
    }
}

wrap_download_handler! {
    struct TabDownload;

    impl DownloadHandler {
        fn can_download(&self, browser: Option<&mut Browser>, _url: Option<&CefString>, _request_method: Option<&CefString>) -> ::std::os::raw::c_int {
            // Tab AI đang điều khiển không được tải file khi người dùng chưa đồng ý.
            if crate::shell::ai::blocks_download(browser.map(|b| b.identifier()).unwrap_or(-1)) {
                defer(|sh| sh.ui_call(&format!("__dw.toast({})", serde_json::to_string(tr("Đã chặn trang tự tải file trong lúc AI điều khiển")).unwrap_or_default())));
                return 0;
            }
            1
        }

        fn on_before_download(
            &self,
            browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> ::std::os::raw::c_int {
            let Some(cb) = callback else { return 0 };
            let Some(item) = download_item else { return 0 };
            let id = item.id();
            let name = opt(suggested_name);
            // File chạy được, lối tắt, ổ đĩa ảo...: hỏi ở thanh bên trước, chưa đặt tên thật cho file.
            if crate::guard::hold_download(browser, Some(item), &name, cb) {
                return 1;
            }
            continue_download(id, &name, cb);
            1
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            callback: Option<&mut DownloadItemCallback>,
        ) {
            let Some(d) = download_item else { return };
            // Sau Save As, lấy tên thật từ đường dẫn CEF báo (có thể khác tên trang gợi ý).
            let path = s(&d.full_path());
            let done = d.is_complete() != 0;
            let canceled = d.is_canceled() != 0 || d.interrupt_reason() == DownloadInterruptReason::USER_CANCELED;
            let failed = !done && !canceled && d.is_interrupted() != 0;
            if (done || canceled || failed) && std::env::var_os("DESKWAY_SELFTEST").is_some() {
                eprintln!("[deskway-download-test] id={} done={done} canceled={canceled} failed={failed} path={} ms={}",
                    d.id(), !path.is_empty(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis());
            }
            let finished_path = download_names().lock().unwrap().update(
                d.id(), Path::new(&path), done || canceled || failed);
            if failed {
                if let Some(dir) = finished_path.as_deref().and_then(Path::parent) {
                    recheck_failed_directory(dir);
                }
            }
            let name = if done {
                std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| s(&d.suggested_file_name()))
            } else {
                s(&d.suggested_file_name())
            };
            let info = crate::shell::Download {
                id: d.id(),
                name,
                path,
                url: s(&d.url()),
                percent: d.percent_complete(),
                received: d.received_bytes(),
                total: d.total_bytes(),
                speed: d.current_speed(),
                state: if done { "done" } else if canceled { "canceled" } else if failed { "failed" } else if d.is_paused() != 0 { "paused" } else { "running" }.into(),
            };
            let cb = callback.cloned();
            defer(move |sh| sh.on_download(info, cb));
        }
    }
}

// ---------------- Quyền (camera, micro, vị trí, thông báo...) ----------------

wrap_permission_handler! {
    struct TabPermission;

    impl PermissionHandler {
        fn on_request_media_access_permission(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut MediaAccessCallback>,
        ) -> ::std::os::raw::c_int {
            let Some(cb) = callback.cloned() else { return 0 };
            let origin = opt(requesting_origin);
            let Some(frame) = frame else { cb.cancel(); return 1 };
            let (frame_id, frame_url) = (s(&frame.identifier()), s(&frame.url()));
            let bid = browser.map(|b| b.identifier()).unwrap_or(-1);
            defer(move |sh| sh.ask_media(bid, frame_id, frame_url, origin, requested_permissions, cb));
            1
        }

        fn on_show_permission_prompt(
            &self,
            browser: Option<&mut Browser>,
            prompt_id: u64,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut PermissionPromptCallback>,
        ) -> ::std::os::raw::c_int {
            let Some(cb) = callback.cloned() else { return 0 };
            let origin = opt(requesting_origin);
            let bid = browser.map(|b| b.identifier()).unwrap_or(-1);
            defer(move |sh| sh.ask_permission(bid, prompt_id, origin, requested_permissions, cb));
            1
        }

        fn on_dismiss_permission_prompt(&self, browser: Option<&mut Browser>, prompt_id: u64, _result: PermissionRequestResult) {
            let Some(browser) = browser else { return };
            let id = browser.identifier();
            defer(move |sh| sh.dismiss_prompt(id, prompt_id));
        }
    }
}

// ---------------- Tìm trong trang ----------------

wrap_find_handler! {
    struct TabFind;

    impl FindHandler {
        fn on_find_result(
            &self,
            browser: Option<&mut Browser>,
            _identifier: ::std::os::raw::c_int,
            count: ::std::os::raw::c_int,
            selection_rect: Option<&Rect>,
            active_match_ordinal: ::std::os::raw::c_int,
            final_update: ::std::os::raw::c_int,
        ) {
            if final_update != 0 {
                let bid = browser.map(|b| b.identifier()).unwrap_or(-1);
                let rect = selection_rect.map(|r| (r.y, r.height));
                defer(move |sh| {
                    sh.on_find_result(count, active_match_ordinal);
                    if active_match_ordinal > 0 {
                        if let Some((y, h)) = rect { sh.find_reveal(bid, y, h); }
                    }
                });
            }
        }
    }
}

wrap_display_handler! {
    struct TabDisplay;

    impl DisplayHandler {
        fn on_address_change(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, url: Option<&CefString>) {
            let (Some(b), Some(f)) = (browser, frame) else { return };
            if f.is_main() == 0 { return; }
            let id = b.identifier();
            let url = opt(url);
            defer(move |sh| sh.on_url(id, url));
        }

        fn on_title_change(&self, browser: Option<&mut Browser>, title: Option<&CefString>) {
            let Some(b) = browser else { return };
            let id = b.identifier();
            let title = opt(title);
            defer(move |sh| sh.on_title(id, title));
        }

        fn on_console_message(
            &self,
            browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            source: Option<&CefString>,
            line: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            // Chỉ khi chạy thử: ghi lỗi JS của giao diện Deskway (trang file: thì window.onerror chỉ thấy "Script error").
            if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                let (m, src) = (opt(message), opt(source));
                if m.starts_with("Uncaught") && (src.starts_with("file:") || src.starts_with("deskway:")) {
                    eprintln!("[deskway-js] {m} ({}:{line})", src.rsplit('/').next().unwrap_or(""));
                }
            }
            // Chỉ còn các dòng nhật ký khi chạy thử. Mọi lệnh từ script trên trang đi qua tin
            // dw-page (hàm native trong closure, xem app.rs): trang viết console.log("[deskway-...]")
            // không còn điều khiển được Deskway.
            if let Some(b) = browser {
                let id = b.identifier();
                let m = opt(message);
                if m.starts_with("[deskway-frozencheck]") && std::env::var_os("DESKWAY_SELFTEST").is_some() {
                    eprintln!("[deskway-cold] browser {id}: {m}");
                    return 1;
                }
                if m.starts_with("[deskway-resume]") && std::env::var("DESKWAY_SELFTEST").is_ok() {
                    defer(move |sh| sh.on_resume_probe(id, m));
                    return 1;
                }
            }
            // Khi tự kiểm tra: in nhật ký của mô-đun YouTube ra stderr để CI đọc được.
            if std::env::var("DESKWAY_SELFTEST").is_ok() {
                let m = opt(message);
                if m.starts_with("[deskway-yt]") || m.starts_with("[deskway-loginprobe]") {
                    eprintln!("{m}");
                }
            }
            0
        }

        fn on_favicon_urlchange(&self, browser: Option<&mut Browser>, icon_urls: Option<&mut CefStringList>) {
            let Some(b) = browser else { return };
            let id = b.identifier();
            let icon = icon_urls
                .map(|l| std::mem::take(l).into_iter().next().unwrap_or_default())
                .unwrap_or_default();
            defer(move |sh| sh.on_favicon(id, icon));
        }
    }
}

wrap_life_span_handler! {
    struct TabLife;

    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: ::std::os::raw::c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            user_gesture: ::std::os::raw::c_int,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            let url = opt(target_url);
            let opener = browser.map(|b| b.identifier()).unwrap_or(-1);
            // Cửa sổ popup thật (đăng nhập OAuth, thanh toán) giữ nguyên để trang mở nó vẫn liên lạc được.
            if target_disposition == WindowOpenDisposition::NEW_POPUP && user_gesture != 0 {
                return 0;
            }
            // Popup không do người dùng bấm: chặn (popup quảng cáo).
            if target_disposition == WindowOpenDisposition::NEW_POPUP {
                return 1;
            }
            if target_disposition == WindowOpenDisposition::NEW_WINDOW {
                // Shift+bấm: xem nhanh trong khung nổi (Peek của Arc, Glance của Zen).
                defer(move |sh| sh.open_peek_from(opener, url));
                return 1;
            }
            let background = target_disposition == WindowOpenDisposition::NEW_BACKGROUND_TAB;
            defer(move |sh| sh.open_from(opener, url, background));
            1
        }

        fn on_after_created(&self, _browser: Option<&mut Browser>) {
            BROWSERS.fetch_add(1, Ordering::SeqCst);
        }

        fn do_close(&self, browser: Option<&mut Browser>) -> ::std::os::raw::c_int {
            // Với tab: trả về 1 để CEF không đóng cả cửa sổ; vỏ tự gỡ view của tab.
            // Với popup (cửa sổ riêng): để CEF đóng cửa sổ như bình thường.
            let Some(b) = browser else { return 0 };
            let id = b.identifier();
            if !APP_CLOSING.load(Ordering::SeqCst) && tab_browsers().lock().unwrap().contains(&id) {
                defer(move |sh| sh.on_browser_closed(id));
                return 1;
            }
            0
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(b) = browser {
                let id = b.identifier();
                tab_browsers().lock().unwrap().remove(&id);
                reset_blocked(id);
                defer(move |sh| sh.on_browser_closed(id));
            }
            browser_closed();
        }
    }
}

/// Gắn (hoặc thay) bảng CSS của Boost trên trang; chuỗi rỗng là gỡ.
pub fn boost_js(css: &str) -> String {
    format!(
        "(()=>{{try{{let s=window.__dwBoost;if(!s){{s=new CSSStyleSheet();window.__dwBoost=s;document.adoptedStyleSheets=[...document.adoptedStyleSheets,s];}}s.replaceSync({});}}catch(e){{}}}})();",
        serde_json::to_string(css).unwrap_or_default()
    )
}

wrap_load_handler! {
    struct TabLoad;

    impl LoadHandler {
        fn on_load_error(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error_code: Errorcode,
            _error_text: Option<&CefString>,
            failed_url: Option<&CefString>,
        ) {
            let (Some(b), Some(f)) = (browser, frame) else { return };
            if f.is_main() == 0 { return; }
            // Trang lỗi: không phục hồi vị trí cuộn của trang cũ.
            let bid = b.identifier();
            defer(move |sh| sh.wake_failed(bid));
            let kind = match error_code {
                Errorcode::ABORTED | Errorcode::BLOCKED_BY_CLIENT => return,
                Errorcode::INTERNET_DISCONNECTED => "offline",
                Errorcode::NAME_NOT_RESOLVED | Errorcode::NAME_RESOLUTION_FAILED => "dns",
                Errorcode::TIMED_OUT | Errorcode::CONNECTION_TIMED_OUT | Errorcode::DNS_TIMED_OUT => "timeout",
                Errorcode::CONNECTION_REFUSED | Errorcode::CONNECTION_RESET | Errorcode::CONNECTION_CLOSED
                | Errorcode::CONNECTION_ABORTED | Errorcode::CONNECTION_FAILED | Errorcode::ADDRESS_UNREACHABLE
                | Errorcode::EMPTY_RESPONSE | Errorcode::NETWORK_CHANGED | Errorcode::TOO_MANY_REDIRECTS
                | Errorcode::SSL_PROTOCOL_ERROR | Errorcode::SSL_VERSION_OR_CIPHER_MISMATCH => "conn",
                Errorcode::SSL_PINNED_KEY_NOT_IN_CERT_CHAIN | Errorcode::SSL_SERVER_CERT_BAD_FORMAT
                | Errorcode::SSL_SERVER_CERT_CHANGED | Errorcode::QUIC_CERT_ROOT_NOT_KNOWN
                | Errorcode::ECH_FALLBACK_CERTIFICATE_INVALID => "cert",
                code if code.get_raw() > Errorcode::CERT_END.get_raw()
                    && code.get_raw() <= Errorcode::CERT_COMMON_NAME_INVALID.get_raw() => "cert",
                _ => return,
            };
            let failed = opt(failed_url);
            let Ok(url) = url::Url::parse(&failed) else { return };
            if !matches!(url.scheme(), "http" | "https") || s(&f.url()) != failed { return; }

            // CEF không báo on_address_change cho trang lỗi. Không lưu thông tin đăng nhập vào phiên.
            let id = b.identifier();
            let address = if url.username().is_empty() && url.password().is_none() {
                failed
            } else {
                format!("{}{}", &url[..url::Position::BeforeUsername], &url[url::Position::BeforeHost..])
            };
            defer(move |sh| sh.on_url(id, address));

            // Chỉ thay nội dung tài liệu lỗi của Chromium. Nút tải lại dùng chính lượt điều hướng này.
            // Không đưa đường dẫn, thông tin đăng nhập hay chuỗi truy vấn vào trang lỗi.
            let data = serde_json::json!({
                "kind": kind,
                "host": &url[url::Position::BeforeHost..url::Position::AfterPort],
                "theme": crate::settings_global().theme,
                "look": crate::settings_global().look,
            });
            let page = serde_json::json!(crate::ui::ERROR_HTML);
            let js = format!(r#"(() => {{
                if (location.href !== 'chrome-error://chromewebdata/') return;
                const show = () => {{
                    // Chỉ thay trang lỗi mạng của Chromium (#main-frame-error). Trang cảnh báo chứng chỉ có CSP chặn
                    // script viết vào (thay nó sẽ ra trang trắng): giữ trang đó, chữ của nó đã theo tiếng của Deskway,
                    // và chỉ đổi màu, chữ, nút cho giống trang lỗi của Deskway. Vẫn giữ "Nâng cao" để vào tiếp như
                    // Chrome, vì modem, camera trong mạng nhà thường dùng chứng chỉ tự ký.
                    if (!document.getElementById('main-frame-error')) {{
                        if ({data}.kind === 'cert' && document.querySelector('.interstitial-wrapper')) restyle();
                        return;
                    }}
                    // Kết quả kiểm tra DNS đến muộn không được vẽ lại trang lỗi mặc định.
                    window.updateForDnsProbe = undefined;
                    document.open();
                    window.deskwayError = {data};
                    document.write({page});
                    document.close();
                }};
                const restyle = () => {{
                    const d = {data};
                    const dark = d.theme === 'dark' || (d.theme !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches);
                    const calm = d.look === 'calm';
                    const c = dark
                        ? {{ bg: calm ? '#1c1d22' : '#1d1f24', surf: calm ? '#23252b' : '#17181c', ink: '#eceef3', ink2: '#a8acb8', acc: '#86a6f0', on: '#0d1424', bad: '#f0877f' }}
                        : {{ bg: '#ffffff', surf: calm ? '#f4f5f8' : '#ecedf1', ink: calm ? '#171a21' : '#16181d', ink2: '#4d525e', acc: '#3a63c9', on: '#ffffff', bad: '#b42318' }};
                    const r = calm ? '10px' : '8px';
                    const css = `
                        html, body {{ background: ${{c.bg}} !important; color: ${{c.ink}} !important; color-scheme: ${{dark ? 'dark' : 'light'}}; }}
                        body, button, .interstitial-wrapper {{ font-family: "Inter Variable", "Segoe UI", system-ui, sans-serif !important; -webkit-font-smoothing: antialiased; }}
                        .interstitial-wrapper {{ max-width: 560px !important; padding-top: min(18vh, 144px) !important; margin: 0 auto !important; }}
                        h1 {{ color: ${{c.ink}} !important; font-size: ${{calm ? '24px' : '26px'}} !important; line-height: 34px !important; font-weight: ${{calm ? 600 : 500}} !important; letter-spacing: ${{calm ? '0' : '-.01em'}} !important; }}
                        p, #details, #main-message, .error-code {{ color: ${{c.ink2}} !important; }}
                        a {{ color: ${{c.acc}} !important; }}
                        #details {{ background: ${{c.surf}} !important; border-left: 2px solid ${{c.bad}}; border-radius: 0 ${{r}} ${{r}} 0; padding: 12px 16px !important; }}
                        button.primary-button, #primary-button {{ background: ${{c.acc}} !important; color: ${{c.on}} !important; border: 0 !important; border-radius: ${{r}} !important; height: 40px !important; padding: 0 20px !important; font-weight: 500 !important; box-shadow: none !important; }}
                        button.secondary-button, #details-button {{ background: transparent !important; color: ${{c.acc}} !important; border: 0 !important; box-shadow: none !important; }}
                        .icon {{ filter: ${{dark ? 'brightness(1.2)' : 'none'}}; }}
                        /* Lời mời bật "bảo vệ nâng cao của Chrome": Deskway không có chế độ đó. */
                        #enhanced-protection-message {{ display: none !important; }}`;
                    try {{
                        const sheet = new CSSStyleSheet();
                        sheet.replaceSync(css);
                        document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
                        document.documentElement.dataset.deskway = 'cert';
                    }} catch (e) {{}}
                }};
                if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', show, {{once: true}});
                else show();
            }})();"#);
            f.execute_java_script(Some(&CefString::from(js.as_str())), Some(&CefString::from("deskway://error")), 1);
        }

        fn on_load_end(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, _http_status_code: ::std::os::raw::c_int) {
            let (Some(b), Some(f)) = (browser, frame) else { return };
            if f.is_main() == 0 { return; }
            let bid = b.identifier();
            defer(move |sh| sh.on_main_loaded(bid));
        }

        fn on_loading_state_change(
            &self,
            browser: Option<&mut Browser>,
            is_loading: ::std::os::raw::c_int,
            can_go_back: ::std::os::raw::c_int,
            can_go_forward: ::std::os::raw::c_int,
        ) {
            let Some(b) = browser else { return };
            let id = b.identifier();
            let (l, bk, fw) = (is_loading != 0, can_go_back != 0, can_go_forward != 0);
            defer(move |sh| sh.on_loading(id, l, bk, fw));
        }

        fn on_load_start(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, _transition_type: TransitionType) {
            let (Some(b), Some(f)) = (browser, frame) else { return };
            // Script trên trang (âm thanh, đăng nhập, xem nhanh, DOMContentLoaded, ẩn quảng cáo,
            // ẩn phần tử) đã chạy từ on_context_created với hàm native trong closure (xem app.rs).
            let bid = b.identifier();
            if f.is_main() == 0 {
                let id = s(&f.identifier());
                defer(move |sh| sh.on_permission_frame_load(bid, id));
                return;
            }
            defer(move |sh| { sh.on_media_reset(bid); sh.on_live(bid, false); sh.on_main_load_start(bid); });
            reset_blocked(b.identifier());
            let url = s(&f.url());
            // Cho script trang biết: có quét class/id để ẩn quảng cáo không (chặn quảng cáo đang bật,
            // trang không nằm trong danh sách cho phép; DESKWAY_COSM_OFF chỉ để chụp ảnh "trước" khi
            // so sánh trong bài thử), và phím xem nhanh đang đặt (để script không chặn Alt/Ctrl+bấm
            // khi người dùng đặt phím khác).
            send_page_config(f);
            if let Some(css) = crate::blocker::cosmetic_css(&url) {
                // Dùng adoptedStyleSheets để không vướng chính sách CSP của trang.
                let js = format!(
                    "(()=>{{try{{const s=new CSSStyleSheet();s.replaceSync({css});document.adoptedStyleSheets=[...document.adoptedStyleSheets,s];}}catch(e){{}}}})();",
                    css = serde_json::to_string(&css).unwrap_or_default()
                );
                f.execute_java_script(Some(&CefString::from(js.as_str())), Some(&CefString::from("deskway://adblock")), 0);
            }
            if let Some(css) = crate::settings_global().boost_css(&crate::model::host_of(&url)) {
                f.execute_java_script(Some(&CefString::from(boost_js(&css).as_str())), Some(&CefString::from("deskway://boost")), 0);
            }
            if let Some(css) = crate::settings_global().zap_css(&crate::model::host_of(&url)) {
                let js = format!(
                    "(()=>{{try{{const s=new CSSStyleSheet();s.replaceSync({css});document.adoptedStyleSheets=[...document.adoptedStyleSheets,s];}}catch(e){{}}}})();",
                    css = serde_json::to_string(&css).unwrap_or_default()
                );
                f.execute_java_script(Some(&CefString::from(js.as_str())), Some(&CefString::from("deskway://zap")), 0);
            }
        }
    }
}

wrap_request_handler! {
    struct TabRequest {
        resources: ResourceRequestHandler,
    }

    impl RequestHandler {
        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            is_navigation: ::std::os::raw::c_int,
            is_download: ::std::os::raw::c_int,
            _request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut ::std::os::raw::c_int>,
        ) -> Option<ResourceRequestHandler> {
            if is_download != 0 {
                return None;
            }
            if is_navigation != 0 {
                // Điều hướng chỉ cần bộ lọc chèn script cho khung chính (xem ScriptletNavHandler).
                return Some(ScriptletNavHandler::new());
            }
            Some(self.resources.clone())
        }

        fn on_before_browse(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: ::std::os::raw::c_int,
            _is_redirect: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            // Cửa hàng Chrome chỉ cài được tiện ích trong cửa sổ kiểu Chrome: bấm vào liên kết cửa hàng
            // trong tab thường thì mở trang đó ở cửa sổ kiểu Chrome, nút "Thêm vào Chrome" mới chạy.
            let Some(b) = browser else { return 0 };
            let Some(frame) = frame else { return 0 };
            let method = request.as_ref().map(|r| s(&r.method())).unwrap_or_default();
            let url = request.map(|r| s(&r.url())).unwrap_or_default();
            // Trang lừa đảo, mã độc: huỷ trước khi gửi yêu cầu, hiện trang cảnh báo.
            if crate::guard::on_browse(b, frame, &url) {
                return 1;
            }
            if frame.is_main() == 0 {
                return 0;
            }
            let bid = b.identifier();
            let site = PINNED_SITES.get().and_then(|m| m.lock().ok()).and_then(|m| m.get(&bid).cloned());
            if pinned_link_to_other_site(site.as_deref(), &url, _user_gesture != 0, _is_redirect != 0, &method) {
                let u = url.clone();
                defer(move |sh| sh.open_peek_from(bid, u));
                return 1;
            }
            // Trang tab mới: bấm một tab trong "Mở gần đây" thì chuyển sang tab đó, không mở trùng.
            let go = if url.starts_with("file:") && url.contains("newtab.html?go=") { url.split("?go=").nth(1) } else { None };
            if let Some(id) = go.and_then(|v| v.split(['&', '#']).next()).and_then(|v| v.parse::<TabId>().ok()) {
                let from = s(&frame.url());
                if from.starts_with("file:") && from.contains("newtab.html") {
                    let bid = b.identifier();
                    defer(move |sh| sh.newtab_go(bid, id));
                }
                return 1;
            }
            // Ô tìm ở trang tab mới: theo đúng luật của thanh lệnh (địa chỉ, tên miền, localhost, IP:cổng,
            // deskway://, @từ khoá, còn lại là tìm kiếm), dùng chung một chỗ xử lý trong vỏ.
            let q = if url.starts_with("file:") && url.contains("newtab.html?q=") { url.split("?q=").nth(1) } else { None };
            if let Some(q) = q {
                let from = s(&frame.url());
                if from.starts_with("file:") && from.contains("newtab.html") {
                    let text = url::form_urlencoded::parse(format!("q={}", q.split('#').next().unwrap_or("")).as_bytes())
                        .find(|(k, _)| k == "q")
                        .map(|(_, v)| v.into_owned())
                        .unwrap_or_default();
                    let bid = b.identifier();
                    defer(move |sh| sh.newtab_query(bid, text));
                }
                return 1;
            }
            if !is_web_store(&url) {
                return 0;
            }
            let alloy = b.host().map(|h| h.runtime_style() == RuntimeStyle::ALLOY).unwrap_or(false);
            if !alloy {
                return 0;
            }
            // Làm sau khi CEF xong lượt điều hướng này, không mở cửa sổ hay đóng tab ngay trong lúc đang điều hướng.
            let fresh = b.can_go_back() == 0;
            let id = b.identifier();
            let _ = (fresh, id);
            open_chrome_window(&url);
            1
        }

        fn on_open_urlfrom_tab(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            target_url: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            // Bấm chuột giữa / Ctrl+bấm vào liên kết: mở tab mới trong cùng đảo.
            let url = opt(target_url);
            let opener = browser.map(|b| b.identifier()).unwrap_or(-1);
            if target_disposition == WindowOpenDisposition::NEW_WINDOW {
                defer(move |sh| sh.open_peek_from(opener, url));
                return 1;
            }
            let background = target_disposition != WindowOpenDisposition::NEW_FOREGROUND_TAB;
            defer(move |sh| sh.open_from(opener, url, background));
            1
        }

        fn on_render_process_terminated(
            &self,
            browser: Option<&mut Browser>,
            _status: TerminationStatus,
            _error_code: ::std::os::raw::c_int,
            _error_string: Option<&CefString>,
        ) {
            if let Some(b) = browser {
                let id = b.identifier();
                defer(move |sh| sh.on_crashed(id));
            }
        }
    }
}

// ---------------- Client cho thanh bên ----------------

wrap_client! {
    pub struct UiClient {
        life: LifeSpanHandler,
        drag: DragHandler,
        request: RequestHandler,
    }

    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(self.life.clone()) }
        fn keyboard_handler(&self) -> Option<KeyboardHandler> { Some(PaneKeys::new()) }
        fn drag_handler(&self) -> Option<DragHandler> { Some(self.drag.clone()) }
        fn request_handler(&self) -> Option<RequestHandler> { Some(self.request.clone()) }

        fn on_process_message_received(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _source_process: ProcessId,
            message: Option<&mut ProcessMessage>,
        ) -> ::std::os::raw::c_int {
            let (Some(frame), Some(msg)) = (frame, message) else { return 0 };
            if s(&msg.name()) != crate::app::MSG_CMD {
                return 0;
            }
            // Kiểm tra lại ở tiến trình chính: chỉ nhận lệnh từ đúng trang thanh bên.
            if !crate::shell::is_ui_page(&s(&frame.url()), &ui_url()) {
                return 1;
            }
            let bid = browser.map(|b| b.identifier()).unwrap_or(-1);
            let text = msg.argument_list().map(|a| s(&a.string(0))).unwrap_or_default();
            if let Some(cmd) = crate::protocol::parse(&text) {
                // Kho mật khẩu chỉ nhận lệnh từ khung chính, không từ iframe nội bộ.
                if cmd.password_vault_requires_main_frame() && frame.is_main() == 0 { return 1; }
                defer(move |sh| sh.handle_from(bid, cmd));
            }
            1
        }
    }
}

pub fn ui_client() -> Client {
    UiClient::new(UiLife::new(), UiDrag::new(), UiRequest::new())
}

wrap_life_span_handler! {
    struct UiLife;

    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: ::std::os::raw::c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            // Thanh bên mở cửa sổ con của chính nó (tên bắt đầu "dw-"): thanh địa chỉ trên trang, bảng nổi.
            // Cửa sổ con dùng chung tiến trình với thanh bên (cùng nhóm duyệt), gần như không tốn thêm RAM.
            let name = opt(_target_frame_name);
            if name.starts_with("dw-") && name.len() < 24 {
                let from = _browser.and_then(|b| b.main_frame()).map(|f| s(&f.url())).unwrap_or_default();
                let from_sidebar = crate::shell::is_sidebar_page(&from);
                if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                    eprintln!("[deskway-pop] xin mở {name} từ {from}: {}", if from_sidebar { "cho" } else { "không cho" });
                }
                if from_sidebar {
                    let _ = PENDING_POP.try_with(|p| *p.borrow_mut() = Some(name));
                    return 0;
                }
                // Tên cửa sổ con của Deskway mà không phải từ thanh bên: không mở thành tab trống.
                return 1;
            }
            let url = opt(target_url);
            defer(move |sh| sh.open_from(-1, url, false));
            1
        }

        fn on_after_created(&self, _browser: Option<&mut Browser>) {
            BROWSERS.fetch_add(1, Ordering::SeqCst);
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(b) = browser {
                let id = b.identifier();
                defer(move |sh| sh.translation_browser_gone(id));
            }
            browser_closed();
        }
    }
}

wrap_drag_handler! {
    struct UiDrag;

    impl DragHandler {
        fn on_draggable_regions_changed(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            regions: Option<&[DraggableRegion]>,
        ) {
            // Chỉ vùng kéo của thanh bên: trang nội bộ (Thư viện, Cài đặt) dùng chung handler này và
            // báo danh sách rỗng, nếu nhận thì cửa sổ mất chỗ kéo.
            let id = browser.map(|b| b.identifier()).unwrap_or(0);
            let regions: Vec<DraggableRegion> = regions.map(|r| r.to_vec()).unwrap_or_default();
            defer(move |sh| sh.set_drag_regions(id, regions));
        }
    }
}

wrap_request_handler! {
    struct UiRequest;

    impl RequestHandler {
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: ::std::os::raw::c_int,
            _is_redirect: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            // Thanh bên không bao giờ rời khỏi trang của nó: liên kết mở thành tab.
            let url = request.map(|r| s(&r.url())).unwrap_or_default();
            let main = frame.map(|f| f.is_main() != 0).unwrap_or(true);
            if main && std::env::var_os("DESKWAY_SELFTEST").is_some() {
                let bid = _browser.as_ref().map(|b| b.identifier()).unwrap_or(-1);
                eprintln!("[deskway-ui-load] trình duyệt {bid} tải {url} (cử chỉ {_user_gesture}, chuyển hướng {_is_redirect})");
            }
            // Thanh bên và trang cài đặt (cùng dùng client này) được tải trang của chính mình;
            // cửa sổ con của thanh bên là trang trống do thanh bên tự vẽ.
            if !main || url.is_empty() || url == "about:blank" || crate::shell::is_ui_page(&url, &ui_url()) {
                return 0;
            }
            defer(move |sh| sh.open_from(-1, url, false));
            1
        }
    }
}

// ---------------- Bảng AI ----------------

wrap_client! {
    struct AiClient {
        life: LifeSpanHandler,
        request: RequestHandler,
    }

    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(self.life.clone()) }
        fn request_handler(&self) -> Option<RequestHandler> { Some(self.request.clone()) }

        fn on_process_message_received(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _source_process: ProcessId,
            message: Option<&mut ProcessMessage>,
        ) -> ::std::os::raw::c_int {
            let (Some(frame), Some(msg)) = (frame, message) else { return 0 };
            if s(&msg.name()) != crate::app::MSG_CMD {
                return 0;
            }
            // Chỉ nhận từ đúng trang của gói AI, và chỉ vào ống lệnh của AI.
            if crate::shell::ai::is_panel(&s(&frame.url()), &ui_url()) {
                let text = msg.argument_list().map(|a| s(&a.string(0))).unwrap_or_default();
                defer(move |sh| sh.ai_message(text));
            }
            1
        }
    }
}

wrap_life_span_handler! {
    struct AiLife;

    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: ::std::os::raw::c_int,
            _target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            1
        }

        fn on_after_created(&self, _browser: Option<&mut Browser>) {
            BROWSERS.fetch_add(1, Ordering::SeqCst);
        }

        fn do_close(&self, _browser: Option<&mut Browser>) -> ::std::os::raw::c_int {
            // Bảng AI là lớp nổi: đóng nó không được đóng cả cửa sổ (vỏ tự gỡ lớp nổi).
            !APP_CLOSING.load(Ordering::SeqCst) as i32
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(b) = browser {
                tab_browsers().lock().unwrap().remove(&b.identifier());
            }
            browser_closed();
        }
    }
}

wrap_request_handler! {
    struct AiRequest;

    impl RequestHandler {
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: ::std::os::raw::c_int,
            _is_redirect: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            // Bảng AI không bao giờ rời trang của nó.
            !crate::shell::ai::is_panel(&request.map(|r| s(&r.url())).unwrap_or_default(), &ui_url()) as i32
        }
    }
}

pub fn ai_client() -> Client {
    AiClient::new(AiLife::new(), AiRequest::new())
}

// ---------------- Delegate cho các view ----------------

wrap_browser_view_delegate! {
    pub struct TabViewDelegate {
        tab: TabId,
    }

    impl ViewDelegate {
        // CefView mặc định lấy bounds hiện tại làm preferred size nếu chưa có kích cỡ
        // riêng. Khi chia, điều đó làm BoxLayout giữ kích cỡ cũ trước khi chia flex.
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: 1, height: 1 }
        }
        fn height_for_width(&self, _view: Option<&mut View>, _width: i32) -> i32 {
            1
        }
    }

    impl BrowserViewDelegate {
        fn on_browser_created(&self, _browser_view: Option<&mut BrowserView>, browser: Option<&mut Browser>) {
            let Some(b) = browser else { return };
            let (id, tab) = (b.identifier(), self.tab);
            tab_browsers().lock().unwrap().insert(id);
            defer(move |sh| sh.on_browser_created(tab, id));
        }

        fn on_popup_browser_view_created(
            &self,
            _browser_view: Option<&mut BrowserView>,
            popup_browser_view: Option<&mut BrowserView>,
            _is_devtools: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let mut d = PopupWindowDelegate::new(std::cell::RefCell::new(popup_browser_view.cloned()));
            window_create_top_level(Some(&mut d));
            1
        }

        fn browser_runtime_style(&self) -> RuntimeStyle {
            // CEF chỉ cho một BrowserView kiểu Chrome trong mỗi cửa sổ, nên tab dùng kiểu Alloy
            // (nhẹ hơn, nhiều view trong một cửa sổ). Tiện ích cài ở cửa sổ kiểu Chrome
            // vẫn chạy trong tab Alloy vì dùng chung hồ sơ.
            RuntimeStyle::ALLOY
        }
    }
}

pub fn sidebar_width() -> i32 {
    SIDEBAR_WIDTH.load(Ordering::Relaxed)
}

pub fn set_sidebar_width(w: i32) {
    SIDEBAR_WIDTH.store(w, Ordering::Relaxed);
}

static SIDEBAR_WIDTH: AtomicI32 = AtomicI32::new(264);

/// Chỗ chừa cho thanh bên trong bố cục. Thanh bên là một lớp nổi đặt lên chỗ này: khi thu gọn kiểu Zen,
/// chỗ chừa chỉ còn khe 8 px, thanh bên hiện đè lên trang khi rê chuột ra mép trái, trang không bị dàn lại.
static SLOT_WIDTH: AtomicI32 = AtomicI32::new(264);

pub fn slot_width() -> i32 {
    SLOT_WIDTH.load(Ordering::Relaxed)
}

pub fn set_slot_width(w: i32) {
    SLOT_WIDTH.store(w, Ordering::Relaxed);
}

// Khung nội dung: sau mỗi lượt xếp của bố cục hộp, đặt các lớp nổi theo khung trang thực tế.
wrap_panel_delegate! {
    pub struct ContentDelegate {}

    impl ViewDelegate {
        fn on_layout_changed(&self, _view: Option<&mut View>, _new_bounds: Option<&Rect>) {
            defer(|sh| sh.regrid());
        }
    }

    impl PanelDelegate {}
}

wrap_panel_delegate! {
    pub struct SlotDelegate {}

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: slot_width(), height: 100 }
        }
        fn minimum_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: slot_width(), height: 100 }
        }
    }

    impl PanelDelegate {}
}

// Nút quanh khung xem nhanh (như Glance của Zen): 1 đóng, 2 mở thành tab, 3 chia đôi.
// Nút 0 là lớp nền mờ phủ trang phía sau: bấm ra ngoài thì đóng.
// Góc bo khung trang: chỉ là hình, bấm vào không làm gì (CEF cần một delegate mới tạo được nút).
wrap_button_delegate! {
    pub struct CornerButton {
        _corner: u8,
    }

    impl ViewDelegate {}

    impl ButtonDelegate {
        fn on_button_pressed(&self, _button: Option<&mut Button>) {}
    }
}

wrap_button_delegate! {
    pub struct GlanceButton {
        action: i32,
        generation: u64,
    }

    impl ViewDelegate {}

    impl ButtonDelegate {
        fn on_button_pressed(&self, _button: Option<&mut Button>) {
            // Không làm ngay trong lúc nút đang xử lý cú bấm: đóng khung xem nhanh xoá luôn cột chứa nút này,
            // Chromium còn dùng nút sau khi hàm này trả về (hiệu ứng bấm) nên cả Deskway tắt ngang (lỗi 0.2.69).
            // Đẩy việc sang lượt sau của vòng sự kiện.
            let a = self.action;
            let generation = self.generation;
            crate::tasks::post_ui_delayed(30, move || crate::shell::defer(move |sh| sh.glance_action(a, generation)));
        }
    }
}

wrap_browser_view_delegate! {
    pub struct UiViewDelegate {}

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: sidebar_width(), height: 600 }
        }
        fn minimum_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: sidebar_width(), height: 200 }
        }
    }

    impl BrowserViewDelegate {
        fn chrome_toolbar_type(&self, _browser_view: Option<&mut BrowserView>) -> ChromeToolbarType {
            ChromeToolbarType::NONE
        }
        fn browser_runtime_style(&self) -> RuntimeStyle {
            // Thanh bên không cần tiện ích Chrome: kiểu Alloy nhẹ hơn.
            RuntimeStyle::ALLOY
        }
        fn on_popup_browser_view_created(
            &self,
            browser_view: Option<&mut BrowserView>,
            popup_browser_view: Option<&mut BrowserView>,
            _is_devtools: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let name = PENDING_POP.try_with(|p| p.borrow_mut().take()).ok().flatten();
            if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                eprintln!("[deskway-pop] view cửa sổ con: {:?}", name);
            }
            let (Some(pv), Some(name)) = (popup_browser_view, name) else { return 0 };
            let parent = browser_view.and_then(|v| v.browser()).map(|b| b.identifier()).unwrap_or(-1);
            let _ = NEW_POPS.try_with(|q| q.borrow_mut().push((parent, name, pv.clone())));
            defer(|sh| sh.attach_pops());
            1
        }
    }
}

thread_local! {
    /// Tên cửa sổ con thanh bên vừa xin mở (on_before_popup), chờ CEF tạo view.
    static PENDING_POP: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// Cửa sổ con đã có view, chờ vỏ gắn vào cửa sổ: (mã trình duyệt thanh bên, tên, view).
    static NEW_POPS: std::cell::RefCell<Vec<(i32, String, BrowserView)>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn take_new_pops() -> Vec<(i32, String, BrowserView)> {
    NEW_POPS.try_with(|q| std::mem::take(&mut *q.borrow_mut())).unwrap_or_default()
}

/// Số cửa sổ thêm đang mở (Ctrl+N).
pub static EXTRA_WINDOWS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

wrap_window_delegate! {
    // Cửa sổ chính (win 0) và các cửa sổ thêm (Ctrl+N). allow: cho đóng thật cửa sổ thêm.
    pub struct MainWindowDelegate {
        win: u32,
        allow: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: 1280, height: 800 }
        }
        fn minimum_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: 640, height: 420 }
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn on_window_created(&self, window: Option<&mut Window>) {
            if let Some(w) = window {
                let w = w.clone();
                let win = self.win;
                if win == 0 {
                    defer(move |sh| sh.on_window_created(w));
                } else {
                    defer(move |sh| sh.on_extra_created(win, w));
                }
            }
        }

        fn initial_bounds(&self, _window: Option<&mut Window>) -> Rect {
            // Mở lại đúng chỗ và cỡ lần trước; cửa sổ thêm lệch xuống một chút để không đè khít.
            let off = 40 * self.win as i32;
            match crate::settings_global().window {
                Some((x, y, w, h)) if w >= 640 && h >= 420 => Rect { x: x + off, y: y + off, width: w, height: h },
                _ => Rect::default(),
            }
        }

        fn initial_show_state(&self, _window: Option<&mut Window>) -> ShowState {
            if self.win == 0 && crate::settings_global().window_maximized { ShowState::MAXIMIZED } else { ShowState::NORMAL }
        }

        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            let win = self.win;
            if win == 0 {
                defer(|sh| sh.on_window_destroyed());
            } else {
                defer(move |sh| sh.on_extra_destroyed(win));
            }
        }

        fn can_close(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            if self.win != 0 {
                // Cửa sổ thêm: đưa tab đang thức về cửa sổ chính trước rồi mới đóng thật.
                if self.allow.load(Ordering::SeqCst) {
                    return 1;
                }
                let win = self.win;
                defer(move |sh| sh.close_window(win));
                return 0;
            }
            if EXTRA_WINDOWS.load(Ordering::SeqCst) > 0 {
                // Còn cửa sổ thêm: đóng chúng trước, cửa sổ chính đóng sau.
                defer(|sh| sh.close_main_with_extras());
                return 0;
            }
            APP_CLOSING.store(true, Ordering::SeqCst);
            defer(|sh| sh.save_now());
            1
        }

        fn on_window_activation_changed(&self, _window: Option<&mut Window>, active: ::std::os::raw::c_int) {
            // Như Zen: cửa sổ không dùng thì thanh bên nhạt đi.
            let on = active != 0;
            let win = self.win;
            defer(move |sh| {
                if on {
                    sh.focus_window(win);
                }
                sh.pane_buttons_activation(win, on);
                sh.with_win_pub(win, &format!("__dw.windowActive({on})"));
            });
        }

        fn on_window_bounds_changed(&self, _window: Option<&mut Window>, _new_bounds: Option<&Rect>) {
            let win = self.win;
            defer(move |sh| sh.on_bounds_of(win));
        }

        fn is_frameless(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            // Không viền như Arc/Zen: nút cửa sổ nằm trong thanh bên.
            (std::env::var("DESKWAY_FRAMED").is_err()) as i32
        }

        fn can_resize(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int { 1 }
        fn can_maximize(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int { 1 }
        fn can_minimize(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int { 1 }

        fn on_accelerator(&self, _window: Option<&mut Window>, command_id: ::std::os::raw::c_int) -> ::std::os::raw::c_int {
            let win = self.win;
            defer(move |sh| {
                sh.focus_window(win);
                sh.on_accelerator(command_id)
            });
            1
        }

        fn window_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::ALLOY
        }
    }
}

wrap_window_delegate! {
    pub struct PopupWindowDelegate {
        view: std::cell::RefCell<Option<BrowserView>>,
    }

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: 520, height: 680 }
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn on_window_created(&self, window: Option<&mut Window>) {
            let (Some(w), Some(v)) = (window, self.view.borrow().clone()) else { return };
            let mut view = View::from(&v);
            w.add_child_view(Some(&mut view));
            w.show();
        }

        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            *self.view.borrow_mut() = None;
        }

        fn can_close(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            match self.view.borrow().as_ref().and_then(|v| v.browser()).and_then(|b| b.host()) {
                Some(h) => h.try_close_browser(),
                None => 1,
            }
        }

        fn window_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::ALLOY
        }
    }
}


// ---------------- Huỷ trình duyệt của tab ngủ ----------------
// Gỡ BrowserView khỏi khung rồi nhả tham chiếu không đủ để CEF huỷ trình duyệt (đo trên CI:
// tab ngủ vẫn còn tiến trình). CEF chắc chắn huỷ trình duyệt khi cây view chứa nó bị dỡ,
// nên đặt view vào một cửa sổ ẩn rồi đóng cửa sổ đó.

wrap_window_delegate! {
    pub struct GraveWindowDelegate {
        view: std::cell::RefCell<Option<BrowserView>>,
    }

    impl ViewDelegate {}

    impl PanelDelegate {}

    impl WindowDelegate {
        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(w) = window else { return };
            if let Some(v) = self.view.borrow().clone() {
                let mut view = View::from(&v);
                w.add_child_view(Some(&mut view));
            }
            *self.view.borrow_mut() = None;
            let w = w.clone();
            crate::tasks::post_ui(move || w.close());
        }

        fn is_frameless(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            1
        }

        fn initial_show_state(&self, _window: Option<&mut Window>) -> ShowState {
            ShowState::HIDDEN
        }

        fn can_close(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            1
        }

        fn window_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::ALLOY
        }
    }
}

// ---------------- Tab tách ra cửa sổ riêng (để xem ở màn hình khác) ----------------

wrap_window_delegate! {
    pub struct DetachWindowDelegate {
        tab: TabId,
        view: std::cell::RefCell<Option<BrowserView>>,
        title: String,
        // released: đặt khi vỏ đã gỡ trang ra (đưa về cửa sổ chính), lúc đó mới cho cửa sổ đóng thật.
        released: std::sync::Arc<std::sync::atomic::AtomicBool>,
        // Cửa sổ nhỏ kiểu Little Zen cho liên kết mở từ ứng dụng khác.
        small: bool,
    }

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            if self.small { Size { width: 880, height: 620 } } else { Size { width: 1100, height: 720 } }
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn on_window_created(&self, window: Option<&mut Window>) {
            let Some(w) = window else { return };
            if let Some(v) = self.view.borrow().clone() {
                let mut view = View::from(&v);
                w.add_child_view(Some(&mut view));
                v.set_visible(1);
            }
            w.set_title(Some(&CefString::from(format!("{} – Deskway", self.title).as_str())));
            let size = if self.small { Size { width: 880, height: 620 } } else { Size { width: 1100, height: 720 } };
            w.center_window(Some(&size));
            w.show();
            w.activate();
            w.bring_to_top();
            *self.view.borrow_mut() = None;
            let tab = self.tab;
            let w2 = w.clone();
            defer(move |sh| sh.on_detached_created(tab, w2));
        }

        fn can_close(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            if self.released.load(std::sync::atomic::Ordering::SeqCst) {
                return 1;
            }
            // Bấm đóng cửa sổ riêng: trang về lại cửa sổ chính, không mất.
            let tab = self.tab;
            defer(move |sh| sh.detached_closed(tab));
            0
        }

        fn window_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::ALLOY
        }
    }
}

pub fn open_detached(tab: TabId, view: BrowserView, title: String, released: std::sync::Arc<std::sync::atomic::AtomicBool>, small: bool) {
    let mut d = DetachWindowDelegate::new(tab, std::cell::RefCell::new(Some(view)), title, released, small);
    window_create_top_level(Some(&mut d));
}

/// Huỷ hẳn trình duyệt trong view (đã gỡ khỏi cửa sổ chính).
pub fn bury(view: BrowserView) {
    let mut d = GraveWindowDelegate::new(std::cell::RefCell::new(Some(view)));
    window_create_top_level(Some(&mut d));
}

// ---------------- Cửa sổ kiểu Chrome cho tiện ích và Cửa hàng Chrome ----------------

wrap_browser_view_delegate! {
    pub struct ChromeViewDelegate {}

    impl ViewDelegate {}

    impl BrowserViewDelegate {
        fn chrome_toolbar_type(&self, _browser_view: Option<&mut BrowserView>) -> ChromeToolbarType {
            // Có thanh địa chỉ và biểu tượng tiện ích của Chrome.
            ChromeToolbarType::NORMAL
        }
        fn browser_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::CHROME
        }
        fn on_popup_browser_view_created(
            &self,
            _browser_view: Option<&mut BrowserView>,
            popup_browser_view: Option<&mut BrowserView>,
            _is_devtools: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let mut d = ChromeWindowDelegate::new(std::cell::RefCell::new(popup_browser_view.cloned()));
            window_create_top_level(Some(&mut d));
            1
        }
    }
}

wrap_window_delegate! {
    pub struct ChromeWindowDelegate {
        view: std::cell::RefCell<Option<BrowserView>>,
    }

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: 1000, height: 720 }
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn on_window_created(&self, window: Option<&mut Window>) {
            let (Some(w), Some(v)) = (window, self.view.borrow().clone()) else { return };
            let mut view = View::from(&v);
            w.add_child_view(Some(&mut view));
            w.set_title(Some(&CefString::from(tr("Deskway – Tiện ích"))));
            w.show();
        }
        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            *self.view.borrow_mut() = None;
        }
        fn can_close(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            match self.view.borrow().as_ref().and_then(|v| v.browser()).and_then(|b| b.host()) {
                Some(h) => h.try_close_browser(),
                None => 1,
            }
        }
        fn window_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::CHROME
        }
    }
}

/// Mở một cửa sổ kiểu Chrome (chrome://extensions, Cửa hàng Chrome, trang popup của tiện ích).
/// Trang của Cửa hàng Chrome (cài tiện ích).
pub fn is_web_store(url: &str) -> bool {
    let host = crate::model::host_of(url);
    host == "chromewebstore.google.com" || (host == "chrome.google.com" && url.contains("/webstore"))
}

/// Mở cửa sổ kiểu Chrome ở lượt sau của vòng lặp giao diện: tạo cửa sổ ngay trong lúc đang xử lý
/// lệnh từ thanh bên hay một lượt điều hướng làm libcef sập trên Windows (đã gặp khi mở Cửa hàng).
pub fn open_chrome_window(url: &str) {
    let url = url.to_string();
    crate::tasks::post_ui_delayed(30, move || open_chrome_window_now(&url));
}

fn open_chrome_window_now(url: &str) {
    let mut client = tab_client();
    let mut delegate = ChromeViewDelegate::new();
    let view = browser_view_create(
        Some(&mut client),
        Some(&CefString::from(url)),
        Some(&BrowserSettings::default()),
        None,
        None,
        Some(&mut delegate),
    );
    let mut w = ChromeWindowDelegate::new(std::cell::RefCell::new(view));
    window_create_top_level(Some(&mut w));
}
