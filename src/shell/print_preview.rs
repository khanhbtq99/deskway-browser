//! Xem trước khi in. Nhân Alloy của CEF không có trang xem trước như Chrome: Ctrl+P chỉ mở hộp in của
//! Windows. Deskway in trang ra một tệp PDF khổ A4 (hàm print_to_pdf của Chromium) rồi mở tệp đó ở tab
//! ngay cạnh, bằng trình xem PDF sẵn có: thấy đúng từng trang sẽ in, bấm nút in của trình xem để in.
//! Tệp nằm trong hồ sơ (print-preview), xoá khi đóng tab, và tệp không còn tab nào giữ thì xoá khi mở lại.

use super::{defer, profile, Shell};
use crate::model::TabId;
use cef::*;

pub(super) fn dir() -> std::path::PathBuf {
    profile().join("print-preview")
}

/// Địa chỉ file:// của một tệp xem trước.
pub(super) fn is_preview(url: &str) -> bool {
    url::Url::parse(url)
        .ok()
        .filter(|u| u.scheme() == "file")
        .and_then(|u| u.to_file_path().ok())
        .is_some_and(|p| p.parent() == Some(dir().as_path()) && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")))
}

/// Trang in thẳng bằng hộp in của Windows, không qua bản xem trước: trang PDF (đã là trang in) và trang nội bộ.
pub(super) fn print_direct(url: &str) -> bool {
    let low = url.to_ascii_lowercase();
    let path = low.split(['?', '#']).next().unwrap_or("");
    !(low.starts_with("http://") || low.starts_with("https://")) || path.ends_with(".pdf")
}

wrap_pdf_print_callback! {
    struct PreviewDone {
        tab: TabId,
    }

    impl PdfPrintCallback {
        fn on_pdf_print_finished(&self, path: Option<&CefString>, ok: ::std::os::raw::c_int) {
            let tab = self.tab;
            let path = path.map(|p| p.to_string()).unwrap_or_default();
            let ok = ok != 0;
            defer(move |sh| sh.print_preview_done(tab, path, ok));
        }
    }
}

impl Shell {
    /// Ctrl+P: in trang ra PDF để xem trước; trang PDF và trang nội bộ thì mở hộp in ngay.
    pub(super) fn print_active(&mut self) {
        let Some(tab) = self.session.active_tab() else { return };
        let url = self.session.tabs.get(&tab).map(|t| t.url.clone()).unwrap_or_default();
        let Some(host) = self.browser(tab).and_then(|b| b.host()) else { return };
        if print_direct(&url) || is_preview(&url) {
            host.print();
            return;
        }
        let d = dir();
        if std::fs::create_dir_all(&d).is_err() {
            host.print();
            return;
        }
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_millis()).unwrap_or(0);
        let path = d.join(format!("in-{tab}-{stamp}.pdf"));
        // Khổ A4 dọc, có màu nền như khi in; lề mặc định của Chromium.
        let settings = PdfPrintSettings {
            paper_width: 8.27,
            paper_height: 11.69,
            print_background: 1,
            ..Default::default()
        };
        self.ui_call(&format!("window.__dw&&__dw.toast({})", serde_json::to_string(crate::i18n::tr("Đang tạo bản xem trước khi in…")).unwrap_or_default()));
        let mut cb = PreviewDone::new(tab);
        host.print_to_pdf(Some(&CefString::from(path.to_string_lossy().as_ref())), Some(&settings), Some(&mut cb));
    }

    fn print_preview_done(&mut self, tab: TabId, path: String, ok: bool) {
        let url = url::Url::from_file_path(&path).map(|u| u.to_string()).unwrap_or_default();
        if !ok || url.is_empty() || !self.session.tabs.contains_key(&tab) {
            let _ = std::fs::remove_file(&path);
            if !ok {
                // In ra PDF không được (trang chặn, hết chỗ...): vẫn còn hộp in của Windows.
                if let Some(h) = self.browser(tab).and_then(|b| b.host()) {
                    h.print();
                }
            }
            return;
        }
        let title = self.session.tabs.get(&tab).map(|s| s.title.clone()).unwrap_or_default();
        let id = self.session.open_tab(&url, Some(tab), true);
        if let Some(t) = self.session.tabs.get_mut(&id) {
            // Nhãn (không phải tiêu đề) để trình xem PDF không đè mất khi tải xong.
            t.label = crate::i18n::format("Xem trước khi in: {t}", &[("t", &title)]);
        }
        self.show_active();
        self.schedule_push();
    }

    /// Tab xem trước vừa đóng: xoá tệp của nó.
    pub(super) fn print_preview_closed(url: &str) {
        if is_preview(url) {
            if let Some(p) = url::Url::parse(url).ok().and_then(|u| u.to_file_path().ok()) {
                let _ = std::fs::remove_file(p);
            }
        }
    }

    /// Lúc mở: xoá tệp xem trước không còn tab nào giữ (tab đã đóng, không gian riêng tư, Deskway tắt ngang).
    pub(super) fn purge_print_previews(&self) {
        let Ok(rd) = std::fs::read_dir(dir()) else { return };
        let keep: Vec<String> = self.session.tabs.values().filter(|t| is_preview(&t.url)).map(|t| t.url.clone()).collect();
        for e in rd.flatten() {
            let u = url::Url::from_file_path(e.path()).map(|u| u.to_string()).unwrap_or_default();
            if !keep.contains(&u) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_or_preview() {
        assert!(print_direct("https://a.test/tai-lieu.PDF?x=1"));
        assert!(print_direct("file:///C:/Users/k/Documents/a.html"));
        assert!(print_direct("deskway://settings"));
        assert!(!print_direct("https://vnexpress.net/bai-viet.html"));
        assert!(!is_preview("https://a.test/print-preview/x.pdf"));
        let p = dir().join("in-1-2.pdf");
        let u = url::Url::from_file_path(&p).map(|u| u.to_string()).unwrap_or_default();
        if !u.is_empty() {
            assert!(is_preview(&u));
        }
    }
}
