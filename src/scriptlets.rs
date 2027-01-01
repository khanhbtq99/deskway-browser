//! Đoạn script nhỏ cho luật `##+js(...)` của uBlock (đặt hằng, chặn đọc thuộc tính, chặn hẹn giờ...).
//! Deskway tự viết các hàm này (assets/scriptlets.js), chỉ cho những tên hay gặp nhất trong
//! danh sách lọc; luật dùng tên khác (kể cả các luật "trusted-") bị bỏ qua như trước.

use adblock::resources::{MimeType, Resource, ResourceType};
use base64::{engine::general_purpose::STANDARD, Engine as _};

const SOURCE: &str = include_str!("../assets/scriptlets.js");

/// Hàm phụ mà script có thể gọi, theo tên trong mã và tên tài nguyên.
const HELPERS: &[(&str, &str)] = &[
    ("dwPat(", "dw-pat.fn"),
    ("dwChain(", "dw-chain.fn"),
    ("dwDesc(", "dw-desc.fn"),
    ("dwNoTimer(", "dw-timer.fn"),
];

/// Tài nguyên cho `Engine::use_resources`.
pub fn resources() -> Vec<Resource> {
    let mut out = Vec::new();
    for block in SOURCE.split("//# ").filter(|b| !b.trim().is_empty()) {
        let (head, body) = block.split_once('\n').unwrap_or((block, ""));
        let mut names = head.split_whitespace();
        let Some(name) = names.next() else { continue };
        let body = body.trim();
        let helper = name.ends_with(".fn");
        let deps: Vec<String> = HELPERS
            .iter()
            .filter(|(call, dep)| *dep != name && body.contains(call))
            .map(|(_, dep)| dep.to_string())
            .collect();
        out.push(Resource {
            name: name.to_string(),
            aliases: names.map(str::to_string).collect(),
            kind: ResourceType::Mime(if helper { MimeType::FnJavascript } else { MimeType::ApplicationJavascript }),
            content: STANDARD.encode(body),
            dependencies: deps,
            permission: Default::default(),
        });
    }
    out
}

/// Quyết định chỗ chèn với phần đầu tài liệu đã nhận.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// Chưa đủ dữ liệu: giữ lại và chờ thêm.
    Wait,
    /// Chèn ở vị trí byte này.
    Insert(usize),
    /// Không chèn, trả trang nguyên vẹn (không chắc chỗ an toàn, bảng mã lạ, trang có CSP...).
    Skip,
}

/// Giữ tối đa bấy nhiêu byte đầu trang để tìm chỗ chèn; quá thì quyết theo cái đã thấy.
pub const HOLD_LIMIT: usize = 16 * 1024;
/// Thẻ meta charset chỉ có tác dụng trong khoảng 1024 byte đầu (Chromium dò trước bảng mã).
const CHARSET_SCAN: usize = 1024;

fn starts_ci(b: &[u8], at: usize, pat: &[u8]) -> bool {
    b.len() >= at + pat.len() && b[at..at + pat.len()].eq_ignore_ascii_case(pat)
}

fn find_from(b: &[u8], at: usize, pat: &[u8]) -> Option<usize> {
    b.get(at..)?.windows(pat.len()).position(|w| w.eq_ignore_ascii_case(pat)).map(|p| p + at)
}

/// Cuối một thẻ mở bắt đầu ở `at` (sau dấu `>`), bỏ qua `>` nằm trong dấu nháy của thuộc tính.
fn tag_end(b: &[u8], at: usize) -> Option<usize> {
    let mut quote = 0u8;
    for (i, &c) in b.iter().enumerate().skip(at + 1) {
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
        } else if c == b'"' || c == b'\'' {
            quote = c;
        } else if c == b'>' {
            return Some(i + 1);
        }
    }
    None
}

/// Chọn chỗ chèn `<script>` để nó chạy trước mọi script của trang:
/// sau thẻ meta charset nếu có trong phần đầu head, không thì ngay sau `<head>`;
/// không có head thì sau `<html>`, sau `<!doctype>`, hay đầu tệp (sau BOM UTF-8).
/// Bỏ qua chú thích HTML và dấu `>` trong dấu nháy. Không chắc thì không chèn.
/// `charset_known`: máy chủ đã nói bảng mã trong tiêu đề, khỏi chờ meta charset.
pub fn decide(b: &[u8], charset_known: bool, ended: bool) -> Decision {
    // Bảng mã không tương thích ASCII (UTF-16/32): không đụng.
    if b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]) || (b.len() >= 2 && (b[0] == 0 || b[1] == 0)) {
        return Decision::Skip;
    }
    // Mới nhận một phần BOM UTF-8: chờ thêm.
    if b.len() < 3 && [0xEFu8, 0xBB, 0xBF].starts_with(b) && !ended {
        return Decision::Wait;
    }
    let begin = if b.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 };
    let full = ended || b.len() >= HOLD_LIMIT;
    let incomplete = if full { Decision::Skip } else { Decision::Wait };
    let (mut doctype, mut html, mut head, mut meta) = (None::<usize>, None::<usize>, None::<usize>, None::<usize>);
    let mut i = begin;
    let stop; // chỗ đầu tiên mà sau đó không còn được chèn
    loop {
        // Chữ thường trước <head> làm trình duyệt mở body ngầm: dừng ở đó.
        let Some(lt) = b.get(i..).and_then(|r| r.iter().position(|&c| c == b'<')).map(|p| p + i) else {
            if b[i..].iter().any(|c| !c.is_ascii_whitespace()) {
                stop = i + b[i..].iter().position(|c| !c.is_ascii_whitespace()).unwrap_or(0);
                break;
            }
            if full {
                stop = b.len();
                break;
            }
            return Decision::Wait;
        };
        if let Some(t) = b[i..lt].iter().position(|c| !c.is_ascii_whitespace()) {
            stop = i + t;
            break;
        }
        if starts_ci(b, lt, b"<!--") {
            match find_from(b, lt + 4, b"-->") {
                Some(e) => { i = e + 3; continue; }
                None => return incomplete,
            }
        }
        if starts_ci(b, lt, b"<!") || starts_ci(b, lt, b"<?") {
            match b[lt..].iter().position(|&c| c == b'>') {
                Some(e) => {
                    if starts_ci(b, lt, b"<!doctype") { doctype = Some(lt + e + 1); }
                    i = lt + e + 1;
                    continue;
                }
                None => return incomplete,
            }
        }
        // Tên thẻ.
        let name_at = if starts_ci(b, lt, b"</") { lt + 2 } else { lt + 1 };
        let name_len = b[name_at..].iter().position(|c| !c.is_ascii_alphanumeric()).unwrap_or(b.len() - name_at);
        if name_at + name_len >= b.len() {
            return incomplete;
        }
        if name_len == 0 {
            // "<" không mở thẻ: là chữ thường.
            stop = lt;
            break;
        }
        let name = b[name_at..name_at + name_len].to_ascii_lowercase();
        let Some(end) = tag_end(b, lt) else { return incomplete };
        if name_at == lt + 2 {
            // Thẻ đóng: </head> hay gì khác đều là hết phần đầu.
            stop = lt;
            break;
        }
        match name.as_slice() {
            b"html" if head.is_none() => html = Some(end),
            b"head" if head.is_none() => head = Some(end),
            b"meta" | b"link" | b"base" => {
                let attrs = b[lt..end].to_ascii_lowercase();
                let has = |p: &[u8]| attrs.windows(p.len()).any(|w| w == p);
                if has(b"content-security-policy") {
                    // Trang tự đặt chính sách chạy script: không chen vào.
                    return Decision::Skip;
                }
                if meta.is_none() && (has(b"charset") && name == b"meta") && lt < CHARSET_SCAN {
                    meta = Some(end);
                }
            }
            b"title" | b"style" | b"noscript" | b"template" => {
                // Nội dung thô của các thẻ này có thể chứa "<": nhảy tới thẻ đóng.
                let close = [b"</".as_slice(), name.as_slice()].concat();
                match find_from(b, end, &close) {
                    Some(c) => match b[c..].iter().position(|&x| x == b'>') {
                        Some(e) => { i = c + e + 1; continue; }
                        None => return incomplete,
                    },
                    None => return incomplete,
                }
            }
            _ => {
                // script, body hay thẻ nội dung bất kỳ: từ đây trang bắt đầu chạy hay hiện.
                stop = lt;
                break;
            }
        }
        i = end;
        // Đã có <head>: máy chủ đã báo bảng mã, hoặc đã qua meta charset / vùng dò bảng mã thì chèn luôn,
        // khỏi giữ byte chờ phần sau (máy chủ chậm).
        if let Some(h) = head {
            if let Some(m) = meta {
                return Decision::Insert(m);
            }
            if charset_known || i >= CHARSET_SCAN {
                return Decision::Insert(h);
            }
        }
    }
    let at = meta.or(head).or(html).or(doctype).unwrap_or(begin);
    if at > stop { Decision::Skip } else { Decision::Insert(at) }
}

/// Chèn script vào luồng HTML đang tải về, theo từng mẩu: giữ phần đầu tới khi `decide` chọn được chỗ,
/// sau đó cho mọi byte đi thẳng.
pub struct Injector {
    head: Option<Vec<u8>>,
    tag: Vec<u8>,
    charset_known: bool,
}

impl Injector {
    pub fn new(js: &str, charset_known: bool) -> Self {
        Self { head: Some(Vec::new()), tag: script_tag(js), charset_known }
    }

    /// `input` None: hết dữ liệu. Byte ra được thêm vào `out`.
    pub fn push(&mut self, input: Option<&[u8]>, out: &mut std::collections::VecDeque<u8>) {
        let ended = input.is_none();
        if let Some(data) = input {
            match self.head.as_mut() {
                Some(h) => h.extend_from_slice(data),
                None => out.extend(data.iter()),
            }
        }
        let Some(h) = self.head.as_ref() else { return };
        match decide(h, self.charset_known, ended) {
            Decision::Wait => {}
            Decision::Insert(at) => {
                let h = self.head.take().unwrap_or_default();
                out.extend(h[..at].iter());
                out.extend(self.tag.iter());
                out.extend(h[at..].iter());
            }
            Decision::Skip => out.extend(self.head.take().unwrap_or_default()),
        }
    }

    pub fn holding(&self) -> bool {
        self.head.is_some()
    }
}

/// Chính sách CSP từ tiêu đề trả lời có chặn script nội tuyến không (chèn vào cũng không chạy).
pub fn csp_blocks_inline(csp: &str) -> bool {
    let csp = csp.to_ascii_lowercase();
    let mut pick = None;
    for name in ["script-src-elem", "script-src", "default-src"] {
        if let Some(d) = csp.split([';', ',']).map(str::trim).find(|d| d.split_whitespace().next() == Some(name)) {
            pick = Some(d.to_string());
            break;
        }
    }
    match pick {
        None => false,
        Some(d) => !d.contains("'unsafe-inline'") || d.contains("'nonce-") || d.contains("'sha") || d.contains("'strict-dynamic'"),
    }
}

/// Bọc script thành thẻ an toàn: chỉ ký tự ASCII (không lệ thuộc bảng mã trang), không đóng thẻ sớm.
pub fn script_tag(js: &str) -> Vec<u8> {
    let mut body = String::with_capacity(js.len() + 16);
    for c in js.chars() {
        if c.is_ascii() {
            body.push(c);
        } else {
            let mut buf = [0u16; 2];
            for u in c.encode_utf16(&mut buf) {
                body.push_str(&format!("\\u{:04x}", u));
            }
        }
    }
    // "</" trong chuỗi JS vẫn đúng nghĩa khi viết "<\/", nhưng không còn đóng được thẻ script.
    let body = body.replace("</", "<\\/").replace("<!--", "<\\!--");
    format!("<script>(function(){{{body}\n}})();</script>").into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resources_parse() {
        let r = resources();
        let set = r.iter().find(|x| x.name == "set-constant.js").unwrap();
        assert!(set.aliases.contains(&"set.js".to_string()));
        assert_eq!(set.dependencies, vec!["dw-chain.fn".to_string()]);
        let acs = r.iter().find(|x| x.name == "abort-current-script.js").unwrap();
        assert!(acs.dependencies.contains(&"dw-pat.fn".to_string()));
        assert!(acs.dependencies.contains(&"dw-desc.fn".to_string()));
        assert!(r.iter().all(|x| !x.dependencies.contains(&x.name)));
    }

    fn at(h: &[u8], known: bool) -> Option<usize> {
        match decide(h, known, true) {
            Decision::Insert(p) => Some(p),
            _ => None,
        }
    }

    #[test]
    fn insert_after_charset() {
        let h = b"<!DOCTYPE html><html lang=vi><head><meta charset=\"utf-8\"><title>x</title><script>a()</script>";
        assert_eq!(&h[..at(h, false).unwrap()], &b"<!DOCTYPE html><html lang=vi><head><meta charset=\"utf-8\">"[..]);
        let h2 = b"<!doctype html><html><head>\n<script>a()</script><meta charset=utf-8>";
        assert_eq!(&h2[..at(h2, false).unwrap()], &b"<!doctype html><html><head>"[..]);
        let h3 = b"<!doctype html><header>x</header><script>";
        assert_eq!(&h3[..at(h3, false).unwrap()], &b"<!doctype html>"[..]);
        assert_eq!(at(b"<script>x</script>", false), Some(0));
    }

    #[test]
    fn bom_and_utf16() {
        let h = b"\xEF\xBB\xBF<script>x</script>";
        assert_eq!(at(h, false), Some(3));
        let h2 = b"\xEF\xBB\xBF<!doctype html><html><head><title>t</title><script>";
        assert_eq!(&h2[..at(h2, false).unwrap()], &b"\xEF\xBB\xBF<!doctype html><html><head>"[..]);
        let u16le: Vec<u8> = "\u{feff}<html><head><script>".encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        assert_eq!(decide(&u16le, false, true), Decision::Skip);
        let u16be: Vec<u8> = "<html><head>".encode_utf16().flat_map(|c| c.to_be_bytes()).collect();
        assert_eq!(decide(&u16be, false, true), Decision::Skip);
    }

    #[test]
    fn comments_quotes_and_raw_text() {
        // <head> trong chú thích và ">" trong thuộc tính không đánh lừa được.
        let h = b"<!doctype html><!-- <head><script> --><html data-x=\"a>b\"><head data-y='<script>'><title>a<b</title><script>";
        let p = at(h, true).unwrap();
        assert!(h[..p].ends_with(b"<head data-y='<script>'>"), "{}", String::from_utf8_lossy(&h[..p]));
        // Chú thích chưa đóng ở cuối: không chèn.
        assert_eq!(decide(b"<!doctype html><!-- <head>", false, true), Decision::Skip);
        assert_eq!(decide(b"<!doctype html><!-- <head>", false, false), Decision::Wait);
        // Chữ trước head: chèn trước chữ đó (sau doctype), không chèn vào giữa nội dung.
        assert_eq!(at(b"<!doctype html>Xin chao<head>", false), Some(15));
    }

    #[test]
    fn csp_meta_and_header() {
        assert_eq!(decide(b"<html><head><meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'none'\"><script>", false, true), Decision::Skip);
        assert!(csp_blocks_inline("default-src 'self'"));
        assert!(csp_blocks_inline("script-src 'self' 'unsafe-inline' 'nonce-abc'"));
        assert!(!csp_blocks_inline("script-src 'self' 'unsafe-inline'; img-src *"));
        assert!(!csp_blocks_inline("frame-ancestors 'self'"));
    }

    #[test]
    fn decides_early_for_slow_servers() {
        // Máy chủ đã báo bảng mã: thấy <head> là chèn, không chờ phần còn lại.
        assert_eq!(decide(b"<!doctype html><html><head>", true, false), Decision::Insert(27));
        // Chưa biết bảng mã: chờ thêm để chèn sau meta charset.
        assert_eq!(decide(b"<!doctype html><html><head>", false, false), Decision::Wait);
        let m = b"<!doctype html><html><head><meta charset=utf-8>";
        assert_eq!(decide(m, false, false), Decision::Insert(m.len()));
        // Nhận từng mẩu nhỏ: cùng kết quả như nhận một lần.
        let h = b"<!doctype html><html lang=vi><head><meta charset=\"utf-8\"><title>x</title><script>a()</script>";
        let whole = decide(h, false, true);
        let mut got = Decision::Wait;
        for n in 1..=h.len() {
            got = decide(&h[..n], false, n == h.len());
            if got != Decision::Wait { break; }
        }
        assert_eq!(got, whole);
    }

    #[test]
    fn chunked_stream_same_as_whole() {
        let page = b"\xEF\xBB\xBF<!doctype html><html><head><meta charset=utf-8><title>T\xE1\xBA\xA1</title><script>a()</script></head><body>x</body></html>";
        let run = |chunks: &[&[u8]]| {
            let mut inj = Injector::new("window.a=1", false);
            let mut out = std::collections::VecDeque::new();
            for c in chunks { inj.push(Some(c), &mut out); }
            inj.push(None, &mut out);
            assert!(!inj.holding());
            out.into_iter().collect::<Vec<u8>>()
        };
        let whole = run(&[page]);
        let bytes: Vec<&[u8]> = page.chunks(1).collect();
        assert_eq!(run(&bytes), whole);
        let threes: Vec<&[u8]> = page.chunks(3).collect();
        assert_eq!(run(&threes), whole);
        let s = String::from_utf8(whole).unwrap();
        assert!(s.starts_with("\u{feff}<!doctype html><html><head><meta charset=utf-8><script>"), "{s}");
        assert_eq!(s.matches("window.a=1").count(), 1);
        // Trang bị bỏ qua vẫn ra nguyên vẹn từng byte.
        let mut inj = Injector::new("x", false);
        let mut out = std::collections::VecDeque::new();
        let odd = b"<html><!-- chua dong";
        inj.push(Some(odd), &mut out);
        inj.push(None, &mut out);
        assert_eq!(out.into_iter().collect::<Vec<u8>>(), odd.to_vec());
    }

    #[test]
    fn tag_is_ascii_and_closed_once() {
        let t = String::from_utf8(script_tag("var a='</script>đ';")).unwrap();
        assert!(t.is_ascii());
        assert_eq!(t.matches("</script>").count(), 1);
        assert!(t.ends_with("</script>"));
    }
}
