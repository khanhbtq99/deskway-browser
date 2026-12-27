//! Gửi một việc sang luồng giao diện (UI) của CEF.

use cef::*;
use std::sync::Mutex;

type Job = Box<dyn FnOnce() + Send + 'static>;

wrap_task! {
    pub struct Closure {
        job: std::sync::Arc<Mutex<Option<Job>>>,
    }

    impl Task {
        fn execute(&self) {
            let job = self.job.lock().ok().and_then(|mut j| j.take());
            if let Some(job) = job {
                job();
            }
        }
    }
}

fn task(f: impl FnOnce() + Send + 'static) -> Task {
    Closure::new(std::sync::Arc::new(Mutex::new(Some(Box::new(f)))))
}

/// Chạy `f` trên luồng UI ở lượt sau của vòng lặp sự kiện.
pub fn post_ui(f: impl FnOnce() + Send + 'static) {
    let mut t = task(f);
    post_task(ThreadId::UI, Some(&mut t));
}

pub fn post_ui_delayed(ms: i64, f: impl FnOnce() + Send + 'static) {
    let mut t = task(f);
    post_delayed_task(ThreadId::UI, Some(&mut t), ms);
}

pub fn on_ui() -> bool {
    currently_on(ThreadId::UI) != 0
}

/// Chuỗi CEF sang String.
pub fn s(v: &CefStringUserfree) -> String {
    CefString::from(v).to_string()
}

pub fn opt(v: Option<&CefString>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}
