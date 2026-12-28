//! Chạy phần AI của Deskway ngoài CEF để thử: nói chuyện qua stdin/stdout với tests/ai/run.js (Electron giữ các tab).
//! Đây là đúng mã `ai::engine` của bản thật; chỉ phần nối trình duyệt là khác.

use deskway_core::ai::engine::{Engine, Host, TabId, TabInfo};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Pipe {
    n: AtomicU64,
    wait: Mutex<HashMap<u64, mpsc::Sender<Value>>>,
}

impl Pipe {
    fn out(&self, v: Value) {
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "{v}");
        let _ = o.flush();
    }
    fn ask(&self, mut v: Value, wait: Duration) -> Result<Value, String> {
        let id = self.n.fetch_add(1, Ordering::SeqCst) + 1;
        let (tx, rx) = mpsc::channel();
        self.wait.lock().unwrap().insert(id, tx);
        v["id"] = id.into();
        self.out(v);
        let r = rx.recv_timeout(wait).map_err(|_| "quá giờ".to_string())?;
        match r.get("error").and_then(|e| e.as_str()) {
            Some(e) => Err(e.to_string()),
            None => Ok(r.get("result").cloned().unwrap_or(Value::Null)),
        }
    }
}

struct H(Arc<Pipe>);
const W: Duration = Duration::from_secs(20);

impl Host for H {
    fn tab(&self, id: TabId) -> Option<TabInfo> {
        let v = self.0.ask(json!({"op": "tab", "tab": id}), W).ok()?;
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let b = |k: &str| v.get(k) == Some(&Value::Bool(true));
        v.is_object().then(|| TabInfo { url: s("url"), title: s("title"), loading: b("loading"), hidden_space: b("private"), visible: b("visible"), opener: v.get("opener").and_then(|x| x.as_u64()) })
    }
    fn active(&self) -> Option<TabId> {
        self.0.ask(json!({"op": "active"}), W).ok()?.as_u64()
    }
    fn cdp(&self, id: TabId, method: &str, params: Value, wait: Duration) -> Result<Value, String> {
        self.0.ask(json!({"op": "cdp", "tab": id, "method": method, "params": params}), wait)
    }
    fn open_tab(&self, url: &str) -> Option<TabId> {
        self.0.ask(json!({"op": "open", "url": url}), W).ok()?.as_u64()
    }
    fn activate(&self, id: TabId) {
        let _ = self.0.ask(json!({"op": "activate", "tab": id}), W);
    }
    fn navigate(&self, id: TabId, url: &str) {
        let _ = self.0.ask(json!({"op": "navigate", "tab": id, "url": url}), W);
    }
    fn back(&self, id: TabId) {
        let _ = self.0.ask(json!({"op": "back", "tab": id}), W);
    }
    fn emit(&self, v: Value) {
        self.0.out(json!({"emit": v}));
    }
    fn mark(&self, id: Option<TabId>) {
        self.0.out(json!({"mark": id}));
    }
    fn allow_download(&self) {
        self.0.out(json!({"allow_download": true}));
    }
}

fn main() {
    let profile = std::path::PathBuf::from(std::env::args().nth(1).expect("thư mục hồ sơ"));
    let pipe = Arc::new(Pipe::default());
    let engine = Engine::new(Arc::new(H(pipe.clone())), profile.clone());
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        if let Some(p) = v.get("panel") {
            engine.handle(p.clone());
        } else if let Some(k) = v.get("key") {
            let c = deskway_core::ai::store::Config::load(&profile);
            deskway_core::ai::store::save_key(&profile, &c.base_url(), k.as_str().unwrap_or("")).unwrap();
        } else if let Some(id) = v.get("id").and_then(|x| x.as_u64()) {
            if let Some(tx) = pipe.wait.lock().unwrap().remove(&id) {
                let _ = tx.send(v);
            }
        }
    }
}
