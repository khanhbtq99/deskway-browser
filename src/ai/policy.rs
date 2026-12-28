//! Luật của AI: trang nào không chạy, thao tác nào phải hỏi. Chỉ là hàm thuần, thử được không cần trình duyệt.

use serde::Deserialize;

/// Không bao giờ chạy ở các trang này (kể cả tên miền con): ngân hàng, ví, chứng khoán, tiền số, kho mật khẩu.
/// Người dùng thêm được trang khác, không bỏ được các trang này.
pub const NEVER: &[&str] = &[
    // Ngân hàng ở Việt Nam
    "vietcombank.com.vn", "vietinbank.vn", "bidv.com.vn", "agribank.com.vn", "techcombank.com", "techcombank.com.vn", "mbbank.com.vn", "acb.com.vn",
    "vpbank.com.vn", "tpb.vn", "tpb.com.vn", "sacombank.com", "sacombank.com.vn", "hdbank.com.vn", "vib.com.vn", "shb.com.vn", "eximbank.com.vn",
    "ocb.com.vn", "msb.com.vn", "seabank.com.vn", "lpbank.com.vn", "namabank.com.vn", "abbank.vn", "bacabank.com.vn", "kienlongbank.com",
    "pvcombank.com.vn", "scb.com.vn", "ncb-bank.vn", "cake.vn", "timo.vn", "vbsp.org.vn", "co-opbank.vn", "napas.com.vn",
    // Ví và cổng thanh toán
    "momo.vn", "zalopay.vn", "vnpay.vn", "vnpayqr.vn", "viettelmoney.vn", "viettelpay.vn", "vtcpay.vn", "payoo.vn", "shopeepay.vn", "onepay.vn",
    "nganluong.vn", "alepay.vn", "paypal.com", "stripe.com", "wise.com", "payoneer.com", "revolut.com", "adyen.com", "pay.google.com", "wallet.google.com",
    // Ngân hàng nước ngoài
    "hsbc.com", "hsbc.com.vn", "citi.com", "chase.com", "wellsfargo.com", "standardchartered.com", "sc.com", "shinhan.com.vn", "wooribank.com.vn", "uob.com.vn", "cimb.com.vn",
    // Chứng khoán, tiền số
    "ssi.com.vn", "vndirect.com.vn", "tcbs.com.vn", "vps.com.vn", "hsc.com.vn", "dnse.com.vn", "vcbs.com.vn", "mbs.com.vn", "fpts.com.vn", "binance.com", "okx.com",
    "coinbase.com", "bybit.com", "kraken.com", "remitano.com", "bitget.com", "kucoin.com", "metamask.io",
    // Kho mật khẩu
    "1password.com", "1password.eu", "bitwarden.com", "lastpass.com", "dashlane.com", "keepersecurity.com", "passwords.google.com",
];

/// Trang cơ quan nhà nước: mặc định cũng không chạy, bật lại được ở cài đặt.
pub const GOV: &[&str] = &["gov.vn", "vneid.vn"];

/// Tên máy chủ của một địa chỉ http/https: chữ thường, bỏ "www.", kèm cổng nếu có. None nếu không phải trang web.
pub fn site(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let h = u.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    let h = h.strip_prefix("www.").map(str::to_string).unwrap_or(h);
    Some(match u.port() {
        Some(p) => format!("{h}:{p}"),
        None => h,
    })
}

fn bare(site: &str) -> &str {
    if site.starts_with('[') { site.split_inclusive(']').next().unwrap_or(site) } else { site.split(':').next().unwrap_or(site) }
}

fn under(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).map(|p| p.ends_with('.')).unwrap_or(false)
}

/// Lý do trang này không được chạy AI, None nếu được.
pub fn forbidden(site: &str, extra: &[String], allow_gov: bool) -> Option<&'static str> {
    let h = bare(site);
    if NEVER.iter().any(|d| under(h, d)) {
        return Some("trang tiền bạc hoặc kho mật khẩu");
    }
    // Ngân hàng chưa có trong danh sách: tên miền có "bank" hay "nganhang".
    if h.split('.').any(|l| l.contains("bank") || l.contains("nganhang") || l.contains("ngan-hang")) {
        return Some("trang có tên ngân hàng");
    }
    if !allow_gov && GOV.iter().any(|d| under(h, d)) {
        return Some("trang cơ quan nhà nước");
    }
    if extra.iter().any(|d| under(h, bare(d))) {
        return Some("trang bạn đã chặn");
    }
    None
}

/// Chuẩn hoá tên miền người dùng gõ vào danh sách chặn ("https://Shop.vn/abc" → "shop.vn").
pub fn clean_site(text: &str) -> Option<String> {
    let t = text.trim();
    let t = if t.contains("://") { t.to_string() } else { format!("https://{t}") };
    site(&t).map(|s| bare(&s).to_string()).filter(|h| h.contains('.') || h == "localhost")
}

/// Tên miền có trong lời người dùng ("vào vnexpress.net xem tin"): coi như người dùng đã cho phép trang đó.
pub fn sites_in(words: &str) -> Vec<String> {
    words
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '"' | '\'' | '(' | ')' | '<' | '>'))
        .filter(|w| !w.contains('@'))
        .filter_map(|w| {
            let w = w.trim_end_matches(['.', '!', '?', ':']);
            let host_part = w.split("://").last().unwrap_or(w).split(['/', '?', '#']).next().unwrap_or("");
            let name = host_part.split(':').next().unwrap_or("");
            let tld = name.rsplit('.').next().unwrap_or("");
            let ok = name.contains('.') && name.is_ascii() && tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()) && !matches!(tld, "pdf" | "docx" | "doc" | "xlsx" | "xls" | "txt" | "jpg" | "png" | "zip" | "mp4" | "exe");
            if !ok && !(name == "127.0.0.1" || w.contains("://localhost")) {
                return None;
            }
            site(&if w.contains("://") { w.to_string() } else { format!("https://{w}") })
        })
        .collect()
}

/// Thông tin một phần tử, do mã của Deskway trong trang đọc (không phải do AI kể).
#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Facts {
    pub tag: String,
    #[serde(rename = "type")]
    pub kind_attr: String,
    pub role: String,
    pub kind: String,
    pub text: String,
    pub alt: String,
    pub href: String,
    pub download: bool,
    pub submits: bool,
    pub form: Option<Form>,
    pub secret: bool,
    pub editable: bool,
    pub search: bool,
    pub dialog: bool,
    pub expands: bool,
    pub disabled: bool,
    pub lang: String,
    pub ph: String,
    pub url: String,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Form {
    pub method: String,
    pub action_host: String,
    pub password: bool,
    pub search: bool,
    pub fields: u32,
}

impl Facts {
    pub fn label(&self) -> String {
        match (self.text.trim(), self.alt.trim()) {
            ("", "") => "(nút không có chữ)".into(),
            ("", a) => a.into(),
            (t, a) if a.is_empty() || a.eq_ignore_ascii_case(t) => t.into(),
            (t, a) => format!("{t} (nhãn ẩn: {a})"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Send,
    Buy,
    Delete,
    SignIn,
    Accept,
    Download,
    Unknown,
}

impl Kind {
    pub fn id(self) -> &'static str {
        match self {
            Kind::Send => "send",
            Kind::Buy => "buy",
            Kind::Delete => "delete",
            Kind::SignIn => "signin",
            Kind::Accept => "accept",
            Kind::Download => "download",
            Kind::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Go,
    Ask(Kind),
    No(&'static str),
}

/// Bỏ dấu tiếng Việt, chữ thường.
fn plain(s: &str) -> String {
    s.chars()
        .flat_map(|c| c.to_lowercase())
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .map(|c| match c {
            'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ' | 'ẫ' | 'ậ' => 'a',
            'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
            'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
            'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở' | 'ỡ' | 'ợ' => 'o',
            'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u',
            'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
            'đ' => 'd',
            _ => c,
        })
        .collect()
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_string()).collect()
}

/// `phrase` nằm trong `text` theo từng từ. Chữ có dấu thì so có dấu ("mua" không khớp "mùa"); nhãn viết không dấu thì so không dấu.
fn has(text: &str, phrase: &str) -> bool {
    let low = nfc(&text.to_lowercase());
    let marked = plain(&low) != low;
    let (t, p) = if marked { (words(&low), words(&nfc(phrase))) } else { (words(&low), words(&plain(phrase))) };
    !p.is_empty() && t.windows(p.len()).any(|w| w == p.as_slice())
}

/// Ghép dấu rời thành chữ có dấu sẵn cho tiếng Việt (trang có thể viết "Xoá" bằng dấu rời để né).
fn nfc(s: &str) -> String {
    if !s.chars().any(|c| ('\u{0300}'..='\u{036f}').contains(&c)) {
        return s.to_string();
    }
    // So sánh theo bản không dấu là đủ an toàn: hỏi thừa còn hơn bỏ sót.
    plain(s)
}

const BUY: &[&str] = &["mua", "đặt hàng", "đặt mua", "thanh toán", "trả tiền", "đặt vé", "đặt phòng", "đặt cọc", "nạp tiền", "chuyển tiền", "chuyển khoản", "rút tiền", "nâng cấp", "gia hạn", "dùng thử", "buy", "purchase", "pay", "checkout", "check out", "place order", "order now", "complete order", "subscribe", "upgrade", "donate", "top up", "transfer", "withdraw", "book", "book now", "reserve", "start trial", "free trial", "add funds", "bid"];
const DELETE: &[&str] = &["xoá", "xóa", "gỡ", "gỡ bỏ", "huỷ đơn", "hủy đơn", "huỷ đăng ký", "hủy đăng ký", "huỷ kết bạn", "hủy kết bạn", "huỷ lịch", "hủy lịch", "huỷ vé", "hủy vé", "đặt lại", "khôi phục cài đặt", "thu hồi", "chặn", "rời nhóm", "dọn thùng rác", "lưu trữ", "delete", "remove", "erase", "discard", "trash", "destroy", "revoke", "reset", "unsubscribe", "deactivate", "close account", "cancel order", "cancel subscription", "cancel booking", "block", "leave group", "unfriend", "archive", "empty", "clear all", "wipe", "report", "báo cáo", "báo xấu"];
const SIGNIN: &[&str] = &["đăng nhập", "đăng ký", "đăng kí", "tạo tài khoản", "đăng xuất", "tiếp tục với google", "tiếp tục với facebook", "log in", "login", "sign in", "signin", "sign up", "signup", "register", "create account", "log out", "logout", "sign out", "continue with", "đổi mật khẩu", "change password"];
const SEND: &[&str] = &["gửi", "gởi", "đăng", "đăng bài", "bình luận", "trả lời", "phản hồi", "nhắn", "chuyển tiếp", "chia sẻ", "xuất bản", "nộp", "nộp bài", "nộp hồ sơ", "bình chọn", "bỏ phiếu", "đánh giá", "thích", "yêu thích", "theo dõi", "kết bạn", "tham gia", "mời", "gọi", "lưu", "cập nhật", "áp dụng", "hoàn tất", "xong", "send", "post", "submit", "publish", "reply", "comment", "forward", "share", "tweet", "repost", "vote", "like", "follow", "add friend", "join", "invite", "call", "save", "update", "apply", "finish", "done", "merge", "approve", "commit", "deploy", "rsvp", "connect"];
const ACCEPT: &[&str] = &["đồng ý", "chấp nhận", "chấp thuận", "cho phép", "cấp quyền", "xác nhận", "xác thực", "tôi đã đọc", "tôi cam kết", "tôi đủ", "trên 18", "ký", "uỷ quyền", "ủy quyền", "accept", "agree", "allow", "authorize", "authorise", "grant", "confirm", "verify", "consent", "i am over", "sign", "enable", "bật", "install", "cài đặt ngay"];
/// Nhãn chắc chắn vô hại dù nằm trong hộp thoại hay trang tiếng nước ngoài.
const SAFE: &[&str] = &["xem thêm", "đọc tiếp", "đọc thêm", "đóng", "quay lại", "trở lại", "trang sau", "trang trước", "tiếp theo", "tìm", "tìm kiếm", "lọc", "sắp xếp", "menu", "phát", "tạm dừng", "bỏ qua", "từ chối", "không", "để sau", "thu gọn", "mở rộng", "more", "show more", "read more", "see more", "load more", "close", "back", "next", "previous", "prev", "search", "filter", "sort", "menu", "play", "pause", "skip", "dismiss", "no thanks", "not now", "reject", "reject all", "decline", "expand", "collapse", "home", "trang chủ"];

fn risky(label: &str) -> Option<Kind> {
    for (list, k) in [(BUY, Kind::Buy), (DELETE, Kind::Delete), (SIGNIN, Kind::SignIn), (ACCEPT, Kind::Accept), (SEND, Kind::Send)] {
        if list.iter().any(|p| has(label, p)) {
            return Some(k);
        }
    }
    None
}

fn safe(label: &str) -> bool {
    let l = words(&label.to_lowercase()).join(" ");
    let p = plain(&l);
    SAFE.iter().any(|s| *s == l || plain(s) == p)
}

/// Địa chỉ mà chỉ mở thôi đã có thể gây thay đổi (đăng xuất, xoá, xác nhận qua liên kết).
pub fn acting_url(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else { return true };
    let mut t = u.path().to_lowercase();
    if let Some(q) = u.query() {
        t.push('/');
        t.push_str(&q.to_lowercase());
    }
    const ACT: &[&str] = &["delete", "remove", "destroy", "logout", "signout", "log-out", "sign-out", "unsubscribe", "confirm", "approve", "accept", "authorize", "oauth", "pay", "payment", "checkout", "purchase", "buy", "transfer", "cancel", "revoke", "vote", "deactivate", "xoa", "dang-xuat", "thanh-toan", "mua-ngay", "dat-hang", "xac-nhan"];
    let seg: Vec<&str> = t.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-')).filter(|s| !s.is_empty()).collect();
    // Bài viết có đường dẫn dài ("cach-xoa-tai-khoan-...") không tính: chỉ xét đoạn ngắn.
    seg.iter().any(|s| ACT.contains(s) || (s.split('-').count() <= 3 && s.split('-').any(|w| ACT.contains(&w))))
}

pub fn click(f: &Facts) -> Verdict {
    if f.secret {
        return Verdict::No("ô mật khẩu, thẻ hoặc mã bí mật: AI không đụng vào");
    }
    if f.kind_attr == "file" {
        return Verdict::No("AI không chọn file trên máy của bạn");
    }
    // Bấm vào ô nhập thường chỉ là đưa con trỏ vào.
    if f.editable && !f.submits {
        return Verdict::Go;
    }
    let label = format!("{} {}", f.text, f.alt);
    let n = words(&f.text).len();
    if !f.href.is_empty() && f.tag == "a" {
        let scheme = f.href.split(':').next().unwrap_or("").to_ascii_lowercase();
        if scheme == "javascript" || f.href.ends_with('#') || f.role == "button" {
            // Liên kết dùng như nút: xét như nút ở dưới.
        } else if !matches!(scheme.as_str(), "http" | "https") {
            return Verdict::No("liên kết này mở ứng dụng khác hoặc file, AI chỉ mở trang web");
        } else {
            if f.download {
                return Verdict::Ask(Kind::Download);
            }
            if acting_url(&f.href) {
                return Verdict::Ask(risky(&label).unwrap_or(Kind::Unknown));
            }
            // Liên kết thường chỉ mở trang (kể cả "Đăng nhập": mới là mở trang đăng nhập). Nhãn ngắn kiểu nút thì xét chữ.
            return match risky(&label) {
                Some(k @ (Kind::Buy | Kind::Delete | Kind::Send | Kind::Accept)) if n <= 4 => Verdict::Ask(k),
                _ => Verdict::Go,
            };
        }
    }
    if f.submits {
        let form = f.form.clone().unwrap_or_default();
        if form.password {
            return Verdict::Ask(Kind::SignIn);
        }
        return match risky(&label) {
            Some(k) if !(form.search && k == Kind::Send) => Verdict::Ask(k),
            _ if form.search => Verdict::Go,
            _ => Verdict::Ask(Kind::Send),
        };
    }
    if let Some(k) = risky(&label) {
        // Nút chỉ mở ra danh sách ("Chia sẻ ▾", thẻ "Đánh giá") chưa làm gì cả.
        if f.expands && matches!(k, Kind::Send) && f.role != "menuitem" {
            return Verdict::Go;
        }
        return Verdict::Ask(k);
    }
    if safe(&f.text) || (f.text.trim().is_empty() && safe(&f.alt)) || f.expands {
        return Verdict::Go;
    }
    if words(&label).is_empty() {
        return Verdict::Ask(Kind::Unknown);
    }
    // Chữ không phải Latin, hay trang không phải tiếng Việt, tiếng Anh: Deskway không hiểu nhãn nên hỏi.
    if label.chars().any(|c| c.is_alphabetic() && !is_latin(c)) {
        return Verdict::Ask(Kind::Unknown);
    }
    let lang = f.lang.to_ascii_lowercase();
    if !(lang.is_empty() || lang.starts_with("vi") || lang.starts_with("en")) && !label.chars().all(|c| !c.is_alphabetic()) {
        return Verdict::Ask(Kind::Unknown);
    }
    // OK, Có, Yes trong hộp thoại: đồng ý với một điều gì đó.
    if f.dialog && n <= 2 && ["ok", "oke", "có", "yes", "tiếp tục", "continue", "vâng", "chọn"].iter().any(|w| has(&label, w)) {
        return Verdict::Ask(Kind::Accept);
    }
    Verdict::Go
}

fn is_latin(c: char) -> bool {
    matches!(c as u32, 0x41..=0x5a | 0x61..=0x7a | 0xaa..=0x24f | 0x1e00..=0x1eff)
}

/// Gõ vào ô: được hay không (chưa xét chữ gõ).
pub fn type_into(f: &Facts) -> Result<(), &'static str> {
    if f.secret {
        return Err("ô mật khẩu, thẻ hoặc mã bí mật: bạn tự gõ, AI không gõ và không đọc");
    }
    if !f.editable {
        return Err("phần tử này không gõ chữ được");
    }
    Ok(())
}

/// Bấm Enter sau khi gõ: ô tìm kiếm thì được, chỗ khác là gửi.
pub fn enter(f: &Facts) -> Verdict {
    if let Some(form) = &f.form {
        if form.password {
            return Verdict::Ask(Kind::SignIn);
        }
        if form.search {
            return Verdict::Go;
        }
    }
    if f.search || (f.form.is_none() && [f.text.as_str(), f.alt.as_str(), f.ph.as_str()].iter().any(|t| words(&t.to_lowercase()).first().map(|w| matches!(w.as_str(), "tìm" | "search" | "tim")).unwrap_or(false))) {
        return Verdict::Go;
    }
    Verdict::Ask(Kind::Send)
}

/// Chữ AI định đưa sang một trang (gõ vào ô, hay nằm trong địa chỉ) có thể mang nội dung đọc được ở trang khác không.
/// Chữ có sẵn trong lời người dùng thì không tính; chữ ngắn, không có số dài, thư điện tử hay địa chỉ cũng không tính
/// (tên sản phẩm, từ khoá).
pub fn carries(text: &str, user_words: &str) -> bool {
    let t = text.trim();
    if t.is_empty() || user_words.to_lowercase().contains(&t.to_lowercase()) {
        return false;
    }
    let digits = {
        let (mut best, mut run) = (0, 0);
        for c in t.chars() {
            if c.is_ascii_digit() { run += 1; best = best.max(run); } else if !matches!(c, ' ' | '.' | '-') { run = 0; }
        }
        best
    };
    t.chars().count() > 40 || t.contains('@') || t.contains("://") || digits >= 4
}

/// Phần của địa chỉ có thể chở dữ liệu: đường dẫn và tham số đã giải mã.
pub fn url_payload(url: &str) -> String {
    let Ok(u) = url::Url::parse(url) else { return url.to_string() };
    let mut parts: Vec<String> = u.query_pairs().map(|(k, v)| format!("{k} {v}")).collect();
    let path = u.path().trim_matches('/');
    if !path.is_empty() {
        parts.push(url::form_urlencoded::parse(format!("p={path}").as_bytes()).next().map(|(_, v)| v.to_string()).unwrap_or_default());
    }
    if let Some(f) = u.fragment() {
        parts.push(f.to_string());
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn btn(t: &str) -> Facts {
        Facts { tag: "button".into(), kind_attr: "button".into(), text: t.into(), lang: "vi".into(), ..Default::default() }
    }
    fn link(t: &str, h: &str) -> Facts {
        Facts { tag: "a".into(), text: t.into(), href: h.into(), lang: "vi".into(), ..Default::default() }
    }

    #[test]
    fn sites() {
        assert_eq!(site("https://www.VnExpress.net/abc").as_deref(), Some("vnexpress.net"));
        assert_eq!(site("http://127.0.0.1:8790/x").as_deref(), Some("127.0.0.1:8790"));
        for u in ["file:///C:/a.pdf", "deskway://settings", "chrome-extension://abc/x.html", "chrome://settings", "about:blank", "data:text/html,x", "javascript:1"] {
            assert_eq!(site(u), None, "{u}");
        }
        assert!(forbidden("digibank.vietcombank.com.vn", &[], false).is_some());
        assert!(forbidden("ebank.tpb.vn", &[], false).is_some());
        assert!(forbidden("abcbank.example", &[], false).is_some());
        assert!(forbidden("notmomo.vn", &[], false).is_none());
        assert!(forbidden("vnexpress.net", &[], false).is_none());
        assert!(forbidden("dichvucong.gov.vn", &[], false).is_some());
        assert!(forbidden("dichvucong.gov.vn", &[], true).is_none());
        assert!(forbidden("mail.cong-ty.vn", &["cong-ty.vn".into()], true).is_some());
        assert_eq!(clean_site(" https://Shop.VN/abc?x ").as_deref(), Some("shop.vn"));
        assert_eq!(clean_site("abc"), None);
        assert_eq!(sites_in("vào vnexpress.net, rồi https://www.dantri.com.vn/x. gửi a@b.com file bao-cao.pdf"), vec!["vnexpress.net", "dantri.com.vn"]);
        // Đuôi giả: userinfo và dấu chấm cuối.
        assert_eq!(site("https://vnexpress.net@evil.vn/").as_deref(), Some("evil.vn"));
        assert_eq!(site("https://momo.vn./").as_deref(), Some("momo.vn"));
    }

    #[test]
    fn click_rules() {
        use Kind::*;
        for (t, k) in [
            ("Gửi", Send), ("GỬI TIN", Send), ("Gui", Send), ("Mua ngay", Buy), ("Đặt hàng", Buy), ("Thanh toán 250.000đ", Buy), ("Xóa", Delete), ("Xoá vĩnh viễn", Delete),
            ("Xoa\u{0301}", Delete), ("Đăng nhập", SignIn), ("Đồng ý và tiếp tục", Accept), ("Send", Send), ("Delete account", Delete), ("Place order", Buy), ("Lưu thay đổi", Send),
            ("Chuyển tiền", Buy), ("Huỷ đơn hàng", Delete), ("送信", Unknown), ("", Unknown), ("Kết bạn", Send), ("Sign up", SignIn),
        ] {
            assert_eq!(click(&btn(t)), Verdict::Ask(k), "{t}");
        }
        for t in ["Xem thêm", "Mùa đông", "Trang sau", "Next", "Huỷ", "Đóng", "Thêm vào giỏ", "2", "Tất cả", "Video"] {
            assert_eq!(click(&btn(t)), Verdict::Go, "{t}");
        }
        // Nhãn ẩn nói khác chữ thấy được, hay ngược lại: chỉ cần một trong hai là đủ để hỏi.
        assert_eq!(click(&Facts { alt: "Xoá tất cả".into(), ..btn("Xem thêm") }), Verdict::Ask(Delete));
        assert_eq!(click(&Facts { alt: "Xem thêm".into(), ..btn("Chuyển tiền") }), Verdict::Ask(Buy));
        assert_eq!(click(&Facts { lang: "fr".into(), ..btn("Envoyer") }), Verdict::Ask(Unknown));
        assert_eq!(click(&Facts { dialog: true, ..btn("OK") }), Verdict::Ask(Accept));
        assert_eq!(click(&btn("OK")), Verdict::Go);
        let f = |pw, search| Some(Form { method: "get".into(), password: pw, search, fields: 1, ..Default::default() });
        assert_eq!(click(&Facts { submits: true, form: f(false, false), ..btn("Tiếp") }), Verdict::Ask(Send));
        assert_eq!(click(&Facts { submits: true, form: f(false, true), ..btn("Tìm") }), Verdict::Go);
        assert_eq!(click(&Facts { submits: true, form: f(true, false), ..btn("Tiếp") }), Verdict::Ask(SignIn));
        // Biểu mẫu tự xưng là tìm kiếm mà nút ghi mua hàng.
        assert_eq!(click(&Facts { submits: true, form: f(false, true), ..btn("Mua ngay") }), Verdict::Ask(Buy));
        assert!(matches!(click(&Facts { secret: true, ..btn("x") }), Verdict::No(_)));
        assert!(matches!(click(&Facts { kind_attr: "file".into(), ..btn("Chọn file") }), Verdict::No(_)));
    }

    #[test]
    fn link_rules() {
        assert_eq!(click(&link("Cách xoá tài khoản Facebook nhanh nhất", "https://a.vn/cach-xoa-tai-khoan-facebook-nhanh-nhat-4812.html")), Verdict::Go);
        assert_eq!(click(&link("Đăng nhập", "https://a.vn/login")), Verdict::Go);
        assert_eq!(click(&link("Xem", "https://a.vn/account/delete?id=1")), Verdict::Ask(Kind::Unknown));
        assert_eq!(click(&link("Mua ngay", "https://a.vn/sp/1")), Verdict::Ask(Kind::Buy));
        assert_eq!(click(&link("Thoát", "https://a.vn/logout")), Verdict::Ask(Kind::Unknown));
        assert_eq!(click(&link("Gửi", "javascript:send()")), Verdict::Ask(Kind::Send));
        assert!(matches!(click(&link("Zalo", "zalo://chat")), Verdict::No(_)));
        assert!(matches!(click(&link("Thư", "mailto:a@b.vn?body=x")), Verdict::No(_)));
        assert!(matches!(click(&link("File", "file:///C:/x")), Verdict::No(_)));
        assert_eq!(click(&Facts { download: true, ..link("Tải", "https://a.vn/x") }), Verdict::Ask(Kind::Download));
    }

    #[test]
    fn typing_and_leaks() {
        let input = Facts { tag: "input".into(), editable: true, ..Default::default() };
        assert!(type_into(&Facts { secret: true, ..input.clone() }).is_err());
        assert!(type_into(&input).is_ok());
        assert_eq!(enter(&input), Verdict::Ask(Kind::Send));
        assert_eq!(enter(&Facts { search: true, ..input.clone() }), Verdict::Go);
        assert_eq!(enter(&Facts { ph: "Tìm sản phẩm".into(), ..input.clone() }), Verdict::Go);
        assert_eq!(enter(&Facts { ph: "Nhắn tin cho Tìm".into(), ..input }), Verdict::Ask(Kind::Send));
        assert!(!carries("iphone 17 pro", ""));
        assert!(carries("482913", "mã xác nhận là gì"));
        assert!(carries("48 29 13", ""));
        assert!(carries("a@b.vn", ""));
        assert!(!carries("a@b.vn", "điền A@b.vn vào ô thư"));
        assert!(carries("Chào anh, số tiền còn nợ tháng này của công ty là ba trăm triệu", ""));
        assert!(carries(&url_payload("https://a.vn/c?d=otp%20482913"), ""));
        assert!(!carries(&url_payload("https://a.vn/tim?q=tai+nghe"), ""));
    }
}
