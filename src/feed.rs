//! Thư mục sống (như Zen): một đảo tab đi theo nguồn tin RSS hoặc Atom, tự thêm bài mới thành tab đang ngủ.

/// Một bài trong nguồn tin.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub title: String,
    pub link: String,
}

/// Tải và đọc nguồn tin. Chạy ở luồng phụ.
pub fn fetch(url: &str) -> Result<(String, Vec<Entry>), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("địa chỉ phải bắt đầu bằng http:// hoặc https://".into());
    }
    // ureq gọi thẳng với https sẽ panic (mặc định là Rustls mà không bật): dùng NativeTls như phần tự cập nhật.
    use ureq::tls::{TlsConfig, TlsProvider};
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .timeout_global(Some(std::time::Duration::from_secs(30)))
        .build()
        .into();
    let mut res = agent
        .get(url)
        .header("User-Agent", "Deskway (RSS)")
        .call()
        .map_err(|e| e.to_string())?;
    let body = res
        .body_mut()
        .with_config()
        .limit(4 * 1024 * 1024)
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let (title, items) = parse(&body);
    if items.is_empty() {
        return Err("không thấy bài nào, có thể đây không phải nguồn tin RSS".into());
    }
    Ok((title, items))
}

/// Đọc RSS 2.0, RSS 1.0 hoặc Atom bằng cách tìm thẻ, đủ cho các nguồn tin thường gặp.
pub fn parse(xml: &str) -> (String, Vec<Entry>) {
    let (tag, atom) = if xml.contains("<entry") && !xml.contains("<item") { ("entry", true) } else { ("item", false) };
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let first = xml.find(&open).unwrap_or(xml.len());
    let title = inner(&xml[..first], "title").map(|t| clean(&t)).unwrap_or_default();
    let mut out = Vec::new();
    let mut rest = &xml[first..];
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        // Bỏ qua thẻ khác bắt đầu cùng chữ (như <items>).
        if !after.starts_with(|c: char| c == '>' || c == ' ' || c == '\n' || c == '\r' || c == '\t') {
            rest = after;
            continue;
        }
        let end = after.find(&close).unwrap_or(after.len());
        let block = &after[..end];
        let t = inner(block, "title").map(|t| clean(&t)).unwrap_or_default();
        let link = if atom { atom_link(block) } else { inner(block, "link").map(|l| clean(&l)).or_else(|| guid_link(block)) };
        if let Some(link) = link.filter(|l| l.starts_with("http")) {
            out.push(Entry { title: if t.is_empty() { link.clone() } else { t }, link });
        }
        rest = &after[end..];
        if out.len() >= 50 {
            break;
        }
    }
    (title, out)
}

fn inner(s: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let mut from = 0;
    loop {
        let i = s[from..].find(&open)? + from;
        let after = &s[i + open.len()..];
        let c = after.chars().next()?;
        if c == '>' || c == ' ' {
            let gt = after.find('>')?;
            if after[..gt].ends_with('/') {
                return None;
            }
            let body = &after[gt + 1..];
            let end = body.find(&format!("</{tag}>"))?;
            return Some(body[..end].to_string());
        }
        from = i + open.len();
    }
}

fn atom_link(block: &str) -> Option<String> {
    let mut best = None;
    let mut rest = block;
    while let Some(i) = rest.find("<link") {
        let after = &rest[i + 5..];
        let gt = after.find('>').unwrap_or(after.len());
        let attrs = &after[..gt];
        let href = attr(attrs, "href");
        let rel = attr(attrs, "rel").unwrap_or_default();
        if let Some(h) = href {
            if rel.is_empty() || rel == "alternate" {
                return Some(clean(&h));
            }
            best.get_or_insert(clean(&h));
        }
        rest = &after[gt..];
    }
    best
}

fn guid_link(block: &str) -> Option<String> {
    inner(block, "guid").map(|g| clean(&g)).filter(|g| g.starts_with("http"))
}

fn attr(attrs: &str, name: &str) -> Option<String> {
    for q in ['"', '\''] {
        let key = format!("{name}={q}");
        if let Some(i) = attrs.find(&key) {
            let v = &attrs[i + key.len()..];
            return v.find(q).map(|e| v[..e].to_string());
        }
    }
    None
}

/// Bỏ CDATA, thẻ HTML lọt vào tiêu đề, và đổi các ký hiệu &amp; ... về chữ.
fn clean(s: &str) -> String {
    let mut t = s.trim().to_string();
    if let Some(x) = t.strip_prefix("<![CDATA[") {
        t = x.strip_suffix("]]>").unwrap_or(x).to_string();
    }
    let mut out = String::new();
    let mut in_tag = false;
    for c in t.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let mut res = String::new();
    let mut rest = out.as_str();
    while let Some(i) = rest.find('&') {
        res.push_str(&rest[..i]);
        let after = &rest[i..];
        let end = after.find(';').filter(|e| *e <= 10);
        let ent = end.map(|e| &after[1..e]);
        let rep = match ent {
            Some("amp") => Some('&'),
            Some("lt") => Some('<'),
            Some("gt") => Some('>'),
            Some("quot") => Some('"'),
            Some("apos") | Some("#39") => Some('\''),
            Some(n) if n.starts_with("#x") => u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32),
            Some(n) if n.starts_with('#') => n[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match (rep, end) {
            (Some(c), Some(e)) => {
                res.push(c);
                rest = &after[e + 1..];
            }
            _ => {
                res.push('&');
                rest = &after[1..];
            }
        }
    }
    res.push_str(rest);
    res.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_rss() {
        let xml = r#"<?xml version="1.0"?><rss><channel><title>VnExpress - Tin mới</title>
            <item><title><![CDATA[Hà Nội rét đậm &amp; mưa]]></title><link>https://vnexpress.net/a-1.html</link></item>
            <item><title>Giá vàng</title><link><![CDATA[https://vnexpress.net/b-2.html]]></link></item>
            </channel></rss>"#;
        let (t, items) = parse(xml);
        assert_eq!(t, "VnExpress - Tin mới");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0], Entry { title: "Hà Nội rét đậm & mưa".into(), link: "https://vnexpress.net/a-1.html".into() });
        assert_eq!(items[1].link, "https://vnexpress.net/b-2.html");
    }

    #[test]
    fn reads_atom() {
        let xml = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title type="text">Releases</title>
            <entry><title>v1.2 &#8211; sửa lỗi</title><link rel="replies" href="https://x.dev/c"/><link href="https://x.dev/v1.2"/></entry>
            </feed>"#;
        let (t, items) = parse(xml);
        assert_eq!(t, "Releases");
        assert_eq!(items, vec![Entry { title: "v1.2 – sửa lỗi".into(), link: "https://x.dev/v1.2".into() }]);
    }
}
