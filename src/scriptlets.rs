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

/// Chèn `<script>` vào đầu tài liệu HTML trước mọi script của trang.
/// Chỗ chèn: sau thẻ meta charset nếu có trước script đầu tiên, không thì sau `<head>`,
/// không có head thì sau `<html>`, rồi sau `<!doctype>`, cuối cùng là đầu tệp.
pub fn insert_point(html: &[u8]) -> usize {
    let low: Vec<u8> = html.iter().map(|b| b.to_ascii_lowercase()).collect();
    let find = |pat: &[u8], from: usize| -> Option<usize> {
        low.get(from..)?.windows(pat.len()).position(|w| w == pat).map(|p| p + from)
    };
    let tag_end = |start: usize| -> Option<usize> { find(b">", start).map(|p| p + 1) };
    let first_script = find(b"<script", 0).unwrap_or(usize::MAX);
    // "<head" phải là thẻ head, không phải "<header".
    let mut head = None;
    let mut from = 0;
    while let Some(p) = find(b"<head", from) {
        if matches!(low.get(p + 5), Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r') | Some(b'/')) {
            head = Some(p);
            break;
        }
        from = p + 5;
    }
    if let Some(h) = head.filter(|h| *h < first_script) {
        let after_head = tag_end(h).unwrap_or(h);
        let mut at = after_head;
        let mut from = after_head;
        while let Some(m) = find(b"<meta", from) {
            if m > first_script {
                break;
            }
            let end = tag_end(m).unwrap_or(m + 5);
            if low[m..end].windows(7).any(|w| w == b"charset") {
                at = end;
                break;
            }
            from = end;
        }
        return at;
    }
    for pat in [&b"<html"[..], &b"<!doctype"[..]] {
        if let Some(p) = find(pat, 0).filter(|p| *p < first_script) {
            if let Some(e) = tag_end(p) {
                return e;
            }
        }
    }
    0
}

/// Đã đủ dữ liệu để chọn chỗ chèn chưa.
pub fn ready(html: &[u8]) -> bool {
    if html.len() >= 64 * 1024 {
        return true;
    }
    let low: Vec<u8> = html.iter().map(|b| b.to_ascii_lowercase()).collect();
    ["<script", "</head", "<body"].iter().any(|p| low.windows(p.len()).any(|w| w == p.as_bytes()))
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

    #[test]
    fn insert_after_charset() {
        let h = b"<!DOCTYPE html><html lang=vi><head><meta charset=\"utf-8\"><title>x</title><script>a()</script>";
        let p = insert_point(h);
        assert_eq!(&h[..p], &b"<!DOCTYPE html><html lang=vi><head><meta charset=\"utf-8\">"[..]);
        let h2 = b"<!doctype html><html><head>\n<script>a()</script><meta charset=utf-8>";
        assert_eq!(&h2[..insert_point(h2)], &b"<!doctype html><html><head>"[..]);
        let h3 = b"<!doctype html><header>x</header><script>";
        assert_eq!(&h3[..insert_point(h3)], &b"<!doctype html>"[..]);
        assert_eq!(insert_point(b"<script>x</script>"), 0);
    }

    #[test]
    fn tag_is_ascii_and_closed_once() {
        let t = String::from_utf8(script_tag("var a='</script>đ';")).unwrap();
        assert!(t.is_ascii());
        assert_eq!(t.matches("</script>").count(), 1);
        assert!(t.ends_with("</script>"));
    }
}
