//! Một việc AI đang làm: phạm vi trang, giới hạn, hỏi người dùng, và từng thao tác trên trang.
//!
//! Bảng AI chỉ gửi được hai loại lệnh: lệnh của người dùng (bắt đầu, dừng, trả lời câu hỏi) và thao tác AI xin làm.
//! Mỗi thao tác chạy ở một luồng ngắn hạn, qua mọi bước kiểm ở đây rồi mới chạm tới trang. Không có việc thì
//! không có luồng nào. Mọi thứ về trang (địa chỉ, tên nút, có phải ô mật khẩu không) lấy từ trình duyệt và từ mã
//! của Deskway trong thế giới riêng của trang, không lấy từ lời AI.

use super::policy::{self, Facts, Kind, Verdict};
use super::store::{self, Config};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const PAGE_JS: &str = include_str!("../../assets/ai-page.js");
const WORLD: &str = "deskway-ai";
/// Số chữ một lần đọc trang.
const READ_MAX: usize = 9000;
const CDP_WAIT: Duration = Duration::from_secs(10);
/// Trang mở hộp thoại (alert, confirm) ngay khi bấm thì cú bấm không trả lời: chờ chừng này rồi báo.
const INPUT_WAIT: Duration = Duration::from_secs(5);
const DIALOG: &str = "Đã bấm. Trang chưa trả lời, có thể đang hiện hộp thoại chờ người dùng bấm. Nói người dùng xem trang, đừng bấm lại.";

pub type TabId = u64;

#[derive(Debug, Clone, Default)]
pub struct TabInfo {
    pub url: String,
    pub title: String,
    pub loading: bool,
    /// Không gian riêng tư hay đang khoá: AI không bao giờ thấy.
    pub hidden_space: bool,
    pub visible: bool,
    pub opener: Option<TabId>,
}

/// Những gì phần này cần từ trình duyệt. Các hàm được phép chờ; không gọi từ luồng giao diện.
pub trait Host: Send + Sync {
    fn tab(&self, id: TabId) -> Option<TabInfo>;
    fn active(&self) -> Option<TabId>;
    fn cdp(&self, id: TabId, method: &str, params: Value, wait: Duration) -> Result<Value, String>;
    fn open_tab(&self, url: &str) -> Option<TabId>;
    fn activate(&self, id: TabId);
    fn navigate(&self, id: TabId, url: &str);
    fn back(&self, id: TabId);
    /// Gửi một tin sang bảng AI.
    fn emit(&self, v: Value);
    /// Đánh dấu tab AI đang điều khiển (None: không tab nào). Tab đang đánh dấu không tự tải file.
    fn mark(&self, id: Option<TabId>);
    /// Người dùng vừa đồng ý: cho tab đang đánh dấu tải file trong chốc lát.
    fn allow_download(&self);
}

#[derive(Default)]
struct Job {
    /// Tăng mỗi lần bắt đầu hay dừng: luồng cũ thấy số khác thì bỏ.
    gen: u64,
    running: bool,
    /// Đang có một thao tác chạy (mỗi lúc một thao tác).
    busy: bool,
    tab: Option<TabId>,
    tabs: Vec<(TabId, bool)>,
    allowed: BTreeSet<String>,
    refused: BTreeSet<String>,
    read: BTreeSet<String>,
    words: String,
    steps: u32,
    max_steps: u32,
    tokens: u64,
    max_tokens: u64,
    typed: Vec<(String, String)>,
    typed_doc: String,
    /// Mã trang của lần đọc gần nhất, theo tab: mã phần tử chỉ dùng được với đúng trang đó.
    docs: HashMap<TabId, String>,
    worlds: HashMap<TabId, i64>,
    answers: HashMap<u64, bool>,
    next_ask: u64,
}

pub struct Engine {
    host: Arc<dyn Host>,
    profile: PathBuf,
    job: Mutex<Job>,
    cv: Condvar,
}

#[derive(Debug)]
enum Stop {
    /// Người dùng bấm Dừng (hoặc đóng bảng): không báo gì cho AI nữa.
    Stopped,
    /// Lỗi hay bị luật chặn: nói cho AI biết lý do.
    Say(String),
    Limit,
}

type R<T> = Result<T, Stop>;

fn say<T>(s: impl Into<String>) -> R<T> {
    Err(Stop::Say(s.into()))
}

fn page_error(code: &str) -> String {
    match code {
        "stale" | "noref" => "Mã phần tử này không thuộc trang đang mở. Đọc lại trang rồi dùng mã mới.",
        "gone" => "Phần tử không còn trên trang. Đọc lại trang.",
        "changed" => "Phần tử đã đổi (chữ hoặc liên kết khác lúc đọc). Chưa làm gì. Đọc lại trang.",
        "covered" => "Phần tử đang bị thứ khác che hoặc nằm ngoài màn hình. Chưa bấm. Đọc lại trang xem có hộp thoại nào đang mở không.",
        "disabled" => "Phần tử đang bị khoá, chưa bấm hay gõ được.",
        "secret" => "Ô mật khẩu, thẻ hoặc mã bí mật: AI không gõ và không đọc. Nhờ người dùng tự gõ.",
        "noedit" => "Phần tử này không gõ chữ được.",
        "nofocus" => "Không đưa được con trỏ vào ô này.",
        "badvalue" => "Ô này không nhận giá trị đó. Ngày viết dạng 2026-12-31, giờ dạng 14:30.",
        "noselect" => "Đây không phải danh sách chọn. Thử bấm vào nó.",
        "nooption" => "Danh sách không có lựa chọn đó.",
        _ => "Trang trả lời không đúng, thử đọc lại trang.",
    }
    .to_string()
}

/// Rút gọn cho dòng trạng thái.
fn short(s: &str, n: usize) -> String {
    let t: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > n { format!("{}…", t.chars().take(n).collect::<String>()) } else { t }
}

fn nonce() -> String {
    let mut b = [0u8; 5];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Bọc nội dung trang để AI không nhầm với lời người dùng. Mã ngẫu nhiên nên trang không giả được dấu kết thúc.
fn wrap(site: &str, body: &str) -> String {
    let n = nonce();
    format!("<<<NOI-DUNG-TRANG {n} {site}\n{}\nHET {n}>>>", body.replace("<<<", "‹‹‹").replace(">>>", "›››"))
}

impl Engine {
    pub fn new(host: Arc<dyn Host>, profile: PathBuf) -> Arc<Engine> {
        Arc::new(Engine { host, profile, job: Mutex::new(Job::default()), cv: Condvar::new() })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Job> {
        self.job.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn cfg(&self) -> Config {
        Config::load(&self.profile)
    }

    fn reply(&self, id: &Value, r: Result<Value, (String, &str)>) {
        self.host.emit(match r {
            Ok(v) => json!({"t": "reply", "id": id, "ok": true, "data": v}),
            Err((e, code)) => json!({"t": "reply", "id": id, "ok": false, "error": e, "code": code}),
        });
    }

    /// Tin từ bảng AI. Trả lời đi qua `Host::emit`, nên hàm này không bao giờ chặn luồng gọi.
    pub fn handle(self: &Arc<Self>, v: Value) {
        let me = self.clone();
        let id = v.get("id").cloned().unwrap_or(Value::Null);
        let text = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        match v.get("cmd").and_then(|c| c.as_str()).unwrap_or("") {
            "stop" => {
                self.stop();
                let gen = self.lock().gen;
                spawn(move || me.clear_marks(gen));
            }
            "answer" => {
                let (ask, yes) = (v.get("ask").and_then(|x| x.as_u64()).unwrap_or(0), v.get("yes") == Some(&Value::Bool(true)));
                self.lock().answers.insert(ask, yes);
                self.cv.notify_all();
            }
            "state" => spawn(move || {
                let s = me.state();
                me.reply(&id, Ok(s));
            }),
            "consent" => spawn(move || {
                let mut c = me.cfg();
                c.consent = c.base_url();
                let r = c.save(&me.profile).map(|_| me.state()).map_err(|e| (e, "error"));
                me.reply(&id, r);
            }),
            "start" => {
                let (t, fresh) = (text("text"), v.get("fresh") == Some(&Value::Bool(true)));
                spawn(move || {
                    let r = me.start(&t, fresh);
                    me.reply(&id, r);
                })
            }
            "finish" => {
                let gen = {
                    let mut j = self.lock();
                    j.running = false;
                    j.gen
                };
                spawn(move || me.clear_marks(gen));
            }
            "extend" => {
                let c = self.cfg();
                let mut j = self.lock();
                j.max_steps = j.steps + c.max_steps;
                j.max_tokens = j.tokens + c.max_tokens;
                j.running = true;
                drop(j);
                self.usage();
                self.reply(&id, Ok(Value::Null));
            }
            "model" => {
                let body = v.get("body").cloned().unwrap_or(Value::Null);
                spawn(move || {
                    let r = me.model(body);
                    me.reply(&id, r);
                })
            }
            "tool" => {
                let (name, args) = (text("name"), v.get("args").cloned().unwrap_or(Value::Null));
                spawn(move || {
                    let r = match me.run_tool(&name, &args) {
                        Ok(s) => Ok(json!({"text": s})),
                        Err(Stop::Say(s)) => Ok(json!({"text": s, "error": true})),
                        Err(Stop::Stopped) => Err(("Đã dừng.".to_string(), "stopped")),
                        Err(Stop::Limit) => Err(("Hết số bước đã đặt cho một việc.".to_string(), "limit")),
                    };
                    me.reply(&id, r);
                })
            }
            _ => self.reply(&id, Err(("Lệnh lạ.".into(), "error"))),
        }
    }

    pub fn state(&self) -> Value {
        let c = self.cfg();
        let tab = self.host.active().and_then(|t| self.host.tab(t));
        let site = tab.as_ref().filter(|t| !t.hidden_space).and_then(|t| policy::site(&t.url));
        let why = match (&tab, &site) {
            (Some(t), _) if t.hidden_space => Some("tab riêng tư hoặc đang khoá"),
            (_, Some(s)) => policy::forbidden(s, &c.blocked, c.allow_gov),
            _ => None,
        };
        json!({
            "provider": c.provider, "target": c.target(), "local": policy::site(&c.base_url()).map(|h| store::is_loopback(h.split(':').next().unwrap_or(""))).unwrap_or(false),
            "model": c.model, "ready": !c.model.is_empty(), "consented": c.consented(),
            "max_steps": c.max_steps, "max_tokens": c.max_tokens,
            "site": site, "title": tab.filter(|t| !t.hidden_space).map(|t| t.title), "refused": why,
        })
    }

    fn usage(&self) {
        let j = self.lock();
        let v = json!({"t": "usage", "steps": j.steps, "max_steps": j.max_steps, "tokens": j.tokens, "max_tokens": j.max_tokens});
        drop(j);
        self.host.emit(v);
    }

    fn step(&self, text: String) {
        self.host.emit(json!({"t": "step", "text": text}));
    }

    /// Bắt đầu một việc, hoặc nhận thêm lời của người dùng trong cùng cuộc trò chuyện (`fresh` là cuộc mới).
    fn start(&self, text: &str, fresh: bool) -> Result<Value, (String, &'static str)> {
        let c = self.cfg();
        if c.model.is_empty() {
            return Err(("Chưa chọn mô hình AI.".into(), "setup"));
        }
        if !c.consented() {
            return Err(("Bạn cần đồng ý gửi nội dung trang tới địa chỉ AI trước.".into(), "consent"));
        }
        let active = self.host.active().and_then(|t| self.host.tab(t).map(|i| (t, i)));
        let mut note = String::new();
        let mut j = self.lock();
        let gen = j.gen + 1;
        if fresh {
            *j = Job { next_ask: j.next_ask, ..Default::default() };
        }
        j.gen = gen;
        j.running = true;
        j.busy = false;
        j.steps = 0;
        j.tokens = 0;
        j.max_steps = c.max_steps.clamp(1, 500);
        j.max_tokens = c.max_tokens.max(1000);
        j.words.push('\n');
        j.words.push_str(text);
        for s in policy::sites_in(text) {
            if policy::forbidden(&s, &c.blocked, c.allow_gov).is_none() {
                j.refused.remove(&s);
                j.allowed.insert(s);
            }
        }
        // Tab đang xem là tab người dùng giao, trừ khi trang đó AI không được chạy.
        if let Some((t, i)) = active {
            match policy::site(&i.url) {
                _ if i.hidden_space => note = "Tab đang mở là tab riêng tư hoặc đang khoá, AI không thấy.".into(),
                Some(s) => match policy::forbidden(&s, &c.blocked, c.allow_gov) {
                    Some(why) => note = format!("Tab đang mở là {why}, AI không chạy ở đó."),
                    None => {
                        j.allowed.insert(s.clone());
                        j.tab = Some(t);
                        if !j.tabs.iter().any(|(x, _)| *x == t) {
                            j.tabs.push((t, false));
                        }
                        note = format!("Tab đang mở, người dùng giao cho AI: {}", wrap(&s, &short(&i.title, 160)));
                    }
                },
                None if crate::safety::original_of(&i.url).is_some() => note = "Tab đang mở là trang Deskway cảnh báo có thể lừa đảo. AI không đọc và không bấm qua cảnh báo.".into(),
                None if i.url.starts_with("file:") => note = "Tab đang mở là file trên máy người dùng, AI không đọc được.".into(),
                None => {}
            }
        }
        if note.is_empty() {
            note = "Chưa có tab trang web nào được giao. Dùng open_url nếu cần mở trang.".into();
        }
        let tab = j.tab;
        drop(j);
        self.host.mark(tab);
        self.usage();
        Ok(json!({"note": note}))
    }

    pub fn stop(&self) {
        {
            let mut j = self.lock();
            j.gen += 1;
            j.running = false;
            j.answers.clear();
        }
        self.cv.notify_all();
        self.host.emit(json!({"t": "stopped"}));
    }

    /// Bỏ viền và dấu trên tab khi việc xong hay dừng (gọi từ luồng phụ).
    pub fn clear_marks(&self, gen: u64) {
        let tabs: Vec<TabId> = {
            let j = self.lock();
            if j.running && j.gen != gen {
                return;
            }
            j.tabs.iter().map(|(t, _)| *t).collect()
        };
        for t in tabs {
            if self.host.tab(t).map(|i| policy::site(&i.url).is_some()).unwrap_or(false) {
                let _ = self.eval(t, "__dwai.done(),__dwai.frame(0)");
                self.awake(t, false);
            }
        }
        if !self.lock().running {
            self.host.mark(None);
        }
    }

    // ---------------- Hỏi mô hình ----------------

    fn model(&self, body: Value) -> Result<Value, (String, &'static str)> {
        let (gen, over) = {
            let j = self.lock();
            if !j.running {
                return Err(("Đã dừng.".into(), "stopped"));
            }
            (j.gen, j.tokens >= j.max_tokens)
        };
        if over {
            return Err(("Hết số token đã đặt cho một việc.".into(), "limit"));
        }
        let c = self.cfg();
        if !c.consented() {
            return Err(("Địa chỉ AI vừa đổi, bạn cần đồng ý lại.".into(), "consent"));
        }
        let len = body.to_string().len();
        if len > 8 << 20 {
            return Err(("Cuộc trò chuyện quá dài. Bạn bắt đầu cuộc mới.".into(), "error"));
        }
        let key = store::load_key(&self.profile, &c.base_url());
        let r = super::net::ask(&c, key.as_deref(), body);
        {
            let mut j = self.lock();
            if let Ok(v) = &r {
                j.tokens += super::net::used_tokens(v, len);
            }
            if j.gen != gen || !j.running {
                return Err(("Đã dừng.".into(), "stopped"));
            }
        }
        self.usage();
        r.map_err(|e| (e, "error"))
    }

    // ---------------- Hỏi người dùng ----------------

    /// Hiện câu hỏi ở bảng AI và chờ. Chỉ nút trên bảng trả lời được; trang web và AI thì không.
    fn ask(&self, gen: u64, mut q: Value) -> R<bool> {
        let id = {
            let mut j = self.lock();
            j.next_ask += 1;
            j.next_ask
        };
        q["t"] = "ask".into();
        q["ask"] = id.into();
        self.host.emit(q);
        let mut j = self.lock();
        loop {
            if j.gen != gen {
                drop(j);
                self.host.emit(json!({"t": "ask_done", "ask": id}));
                return Err(Stop::Stopped);
            }
            if let Some(a) = j.answers.remove(&id) {
                return Ok(a);
            }
            j = self.cv.wait(j).unwrap_or_else(|e| e.into_inner());
        }
    }

    fn live(&self, gen: u64) -> R<()> {
        if self.lock().gen != gen { Err(Stop::Stopped) } else { Ok(()) }
    }

    /// Trang này có được phép chưa; chưa thì hỏi. `url` để người dùng thấy cả địa chỉ sắp mở.
    fn allow_site(&self, gen: u64, site: &str, url: &str) -> R<()> {
        let c = self.cfg();
        if let Some(why) = policy::forbidden(site, &c.blocked, c.allow_gov) {
            return say(format!("{site} là {why}: AI không bao giờ chạy ở đây. Đừng thử cách khác, nói người dùng tự làm phần này."));
        }
        // Trang Deskway đang cảnh báo: chỉ người dùng được chọn "vẫn vào", trên trang cảnh báo.
        if crate::safety::block(url).is_some() {
            return say(format!("Deskway chặn {site} vì nghi là trang lừa đảo. Đừng thử lại hay tìm đường khác, nói cho người dùng biết."));
        }
        {
            let j = self.lock();
            if j.allowed.contains(site) {
                return Ok(());
            }
            if j.refused.contains(site) {
                return say(format!("Người dùng đã từ chối cho AI vào {site}. Đừng xin lại."));
            }
        }
        let yes = self.ask(gen, json!({"kind": "site", "site": site, "url": url}))?;
        let mut j = self.lock();
        if yes {
            j.allowed.insert(site.into());
            Ok(())
        } else {
            j.refused.insert(site.into());
            drop(j);
            say(format!("Người dùng không cho AI vào {site}. Đừng xin lại; làm cách khác hoặc hỏi họ."))
        }
    }

    // ---------------- Trang ----------------

    fn eval_in(&self, tab: TabId, ctx: i64, expr: &str) -> Result<Value, String> {
        let r = self.host.cdp(tab, "Runtime.evaluate", json!({"expression": expr, "contextId": ctx, "returnByValue": true, "silent": true}), CDP_WAIT)?;
        if let Some(e) = r.get("exceptionDetails") {
            return Err(format!("js: {}", e.pointer("/exception/description").and_then(|d| d.as_str()).unwrap_or("lỗi")));
        }
        Ok(r.pointer("/result/value").cloned().unwrap_or(Value::Null))
    }

    /// Chạy một hàm của Deskway trong thế giới riêng của trang. `expr` luôn do Deskway ghép; dữ liệu đi qua JSON.
    fn eval(&self, tab: TabId, expr: &str) -> Result<Value, String> {
        let cached = self.lock().worlds.get(&tab).copied();
        if let Some(c) = cached {
            match self.eval_in(tab, c, expr) {
                Ok(v) => return Ok(v),
                Err(e) if e.contains("context") || e.contains("__dwai") => {}
                Err(e) => return Err(e),
            }
        }
        let tree = self.host.cdp(tab, "Page.getFrameTree", json!({}), CDP_WAIT)?;
        let frame = tree.pointer("/frameTree/frame/id").and_then(|x| x.as_str()).ok_or("không thấy khung trang")?.to_string();
        let w = self.host.cdp(tab, "Page.createIsolatedWorld", json!({"frameId": frame, "worldName": WORLD, "grantUniveralAccess": false}), CDP_WAIT)?;
        let ctx = w.get("executionContextId").and_then(|x| x.as_i64()).ok_or("không vào được trang")?;
        self.eval_in(tab, ctx, PAGE_JS)?;
        self.lock().worlds.insert(tab, ctx);
        self.eval_in(tab, ctx, expr)
    }

    fn page_call(&self, tab: TabId, expr: &str) -> R<Value> {
        let v = self.eval(tab, expr).map_err(|e| {
            if std::env::var_os("DESKWAY_SELFTEST").is_some() {
                eprintln!("[deskway-ai] {e}");
            }
            Stop::Say("Trang không trả lời. Có thể trang đang hiện hộp thoại chờ người dùng bấm, hoặc vừa chuyển trang. Đợi một chút rồi đọc lại.".into())
        })?;
        if let Some(e) = v.get("err").and_then(|e| e.as_str()) {
            return say(page_error(e));
        }
        Ok(v)
    }

    /// Tab đang làm, sau khi qua hết các bước kiểm: còn mở, là trang web, không riêng tư, đang hiện, được phép.
    fn page(&self, gen: u64) -> R<(TabId, String)> {
        self.live(gen)?;
        let Some(tab) = self.lock().tab else { return say("Chưa có tab nào. Dùng open_url để mở trang.") };
        let Some(mut i) = self.host.tab(tab) else {
            let mut j = self.lock();
            j.tabs.retain(|(t, _)| *t != tab);
            j.tab = None;
            return say("Tab đã bị đóng. Dùng open_url để mở trang khác, hoặc hỏi người dùng.");
        };
        if i.hidden_space {
            return say("Tab này nằm trong không gian riêng tư hoặc đang khoá, AI không được xem.");
        }
        if !i.visible {
            self.host.mark(None);
            if !self.ask(gen, json!({"kind": "hidden", "title": short(&i.title, 80)}))? {
                return say("Người dùng đang xem tab khác và không muốn AI làm tiếp. Dừng lại và nói đã làm tới đâu.");
            }
            self.host.activate(tab);
            std::thread::sleep(Duration::from_millis(400));
            i = self.host.tab(tab).ok_or(Stop::Say("Tab đã bị đóng.".into()))?;
        }
        if crate::safety::original_of(&i.url).is_some() {
            return say("Deskway đang cảnh báo trang này có thể lừa đảo. AI không bấm qua cảnh báo; nói cho người dùng biết rồi dừng.");
        }
        let Some(site) = policy::site(&i.url) else {
            return say("Trang đang mở không phải trang web (trang của Deskway, file trên máy, tiện ích...). AI không đọc và không bấm ở đây.");
        };
        self.allow_site(gen, &site, &i.url)?;
        self.host.mark(Some(tab));
        // Người dùng vừa tự bấm hay gõ trên trang: hỏi rồi mới làm tiếp.
        let t = self.page_call(tab, "__dwai.touched(true)")?;
        if t.get("touched") == Some(&Value::Bool(true)) && !self.ask(gen, json!({"kind": "takeover", "site": site}))? {
            return say("Người dùng đã tự làm tiếp. Dừng lại và nói đã làm tới đâu.");
        }
        Ok((tab, site))
    }

    /// Thông tin phần tử theo mã, kèm kiểm trang vẫn là trang đã xét.
    fn facts(&self, tab: TabId, site: &str, r: &str) -> R<(String, Facts)> {
        let doc = self.lock().docs.get(&tab).cloned().unwrap_or_default();
        if doc.is_empty() {
            return say("Chưa đọc trang này. Dùng read_page trước.");
        }
        let v = self.page_call(tab, &format!("__dwai.info({},{})", json!(doc), json!(r)))?;
        let f: Facts = serde_json::from_value(v).map_err(|_| Stop::Say(page_error("")))?;
        self.same_site(site, &f.url)?;
        Ok((doc, f))
    }

    fn same_site(&self, site: &str, url: &str) -> R<()> {
        if policy::site(url).as_deref() != Some(site) { say("Trang vừa chuyển sang địa chỉ khác. Chưa làm gì. Đọc lại trang.") } else { Ok(()) }
    }

    /// Chờ trang yên sau một thao tác.
    fn settle(&self, gen: u64, tab: TabId) -> R<()> {
        std::thread::sleep(Duration::from_millis(350));
        let t0 = Instant::now();
        let mut calm = 0;
        while t0.elapsed() < Duration::from_secs(10) {
            self.live(gen)?;
            let Some(i) = self.host.tab(tab) else { return Ok(()) };
            let ready = !i.loading && (policy::site(&i.url).is_none() || self.eval(tab, "document.readyState").map(|v| v != "loading").unwrap_or(false));
            calm = if ready { calm + 1 } else { 0 };
            if calm >= 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        Ok(())
    }

    fn read(&self, gen: u64, from: usize) -> R<String> {
        let (tab, site) = self.page(gen)?;
        let v = self.page_call(tab, &format!("__dwai.snap({READ_MAX},{from})"))?;
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let n = |k: &str| v.get(k).and_then(|x| x.as_u64()).unwrap_or(0) as usize;
        // Trang có thể đã chuyển đúng lúc đọc: nội dung đọc được phải thuộc trang đã được phép.
        self.same_site(&site, &s("url"))?;
        {
            let mut j = self.lock();
            if j.gen != gen {
                return Err(Stop::Stopped);
            }
            j.read.insert(site.clone());
            if j.typed_doc != s("doc") {
                j.typed.clear();
                j.typed_doc = s("doc");
            }
            j.docs.insert(tab, s("doc"));
        }
        let _ = self.eval(tab, "__dwai.frame(1)");
        let mut head = format!("{}\n{}", short(&s("title"), 160), short(&s("url"), 300));
        if n("height") > n("view") + 40 {
            head.push_str(&format!("\n(đang ở {}% chiều dài trang)", (n("top") * 100) / n("height").saturating_sub(n("view")).max(1)));
        }
        let shown = s("text").encode_utf16().count();
        let mut out = wrap(&site, &format!("{head}\n\n{}", s("text")));
        if from + shown < n("total") {
            out.push_str(&format!("\nCòn {} chữ nữa, đọc tiếp bằng read_page với from={}.", n("total") - from - shown, from + shown));
        }
        Ok(out)
    }

    // ---------------- Thao tác AI xin làm ----------------

    fn run_tool(&self, name: &str, args: &Value) -> R<String> {
        let gen = {
            let mut j = self.lock();
            if !j.running {
                return Err(Stop::Stopped);
            }
            if j.busy {
                return say("Đang có thao tác khác chạy, làm lần lượt từng việc.");
            }
            if j.steps >= j.max_steps {
                return Err(Stop::Limit);
            }
            j.steps += 1;
            j.busy = true;
            j.gen
        };
        self.usage();
        let r = self.tool(gen, name, args);
        let mut j = self.lock();
        if j.gen == gen {
            j.busy = false;
        } else if r.is_ok() {
            return Err(Stop::Stopped);
        }
        r
    }

    fn tool(&self, gen: u64, name: &str, a: &Value) -> R<String> {
        let s = |k: &str| a.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let flag = |k: &str| a.get(k) == Some(&Value::Bool(true));
        match name {
            "read_page" => {
                self.step("Đọc trang".into());
                self.read(gen, a.get("from").and_then(|x| x.as_u64()).unwrap_or(0) as usize)
            }
            "click" => self.click(gen, &s("ref")),
            "type" => self.type_text(gen, &s("ref"), &s("text"), flag("submit"), !flag("append")),
            "select" => self.select(gen, &s("ref"), &s("value")),
            "scroll" => {
                let dir = match s("direction").as_str() { "up" => "up", "top" => "top", "bottom" => "bottom", _ => "down" };
                self.step(format!("Cuộn {}", match dir { "up" => "lên", "top" => "về đầu trang", "bottom" => "xuống cuối trang", _ => "xuống" }));
                let (tab, _) = self.page(gen)?;
                let doc = self.lock().docs.get(&tab).cloned().unwrap_or_default();
                self.page_call(tab, &format!("__dwai.scroll({},{},{})", json!(doc), json!(dir), json!(s("ref"))))?;
                std::thread::sleep(Duration::from_millis(500));
                self.read(gen, 0)
            }
            "open_url" => self.open_url(gen, &s("url"), flag("new_tab")),
            "back" => {
                self.step("Quay lại trang trước".into());
                let (tab, _) = self.page(gen)?;
                self.host.back(tab);
                self.settle(gen, tab)?;
                self.read(gen, 0)
            }
            "tabs" => {
                let (cur, tabs) = { let j = self.lock(); (j.tab, j.tabs.clone()) };
                let list: Vec<String> = tabs
                    .iter()
                    .filter_map(|(t, _)| self.host.tab(*t).filter(|i| !i.hidden_space).map(|i| (t, i)))
                    .map(|(t, i)| format!("{t}{}: {}", if Some(*t) == cur { " (đang làm)" } else { "" }, wrap(&policy::site(&i.url).unwrap_or_default(), &short(&i.title, 100))))
                    .collect();
                Ok(if list.is_empty() { "Chưa có tab nào được giao.".into() } else { format!("Các tab của việc này (tab khác của người dùng AI không thấy):\n{}", list.join("\n")) })
            }
            "switch_tab" => {
                let id = a.get("tab").and_then(|x| x.as_u64().or_else(|| x.as_str().and_then(|s| s.parse().ok()))).unwrap_or(0);
                if !self.lock().tabs.iter().any(|(t, _)| *t == id) {
                    return say("Tab này không thuộc việc đang làm.");
                }
                self.step("Chuyển tab".into());
                self.lock().tab = Some(id);
                self.host.activate(id);
                self.settle(gen, id)?;
                self.read(gen, 0)
            }
            "wait" => {
                let n = a.get("seconds").and_then(|x| x.as_f64()).unwrap_or(2.0).clamp(0.5, 15.0);
                self.step(format!("Đợi {n:.0} giây"));
                let end = Instant::now() + Duration::from_millis((n * 1000.0) as u64);
                while Instant::now() < end {
                    self.live(gen)?;
                    std::thread::sleep(Duration::from_millis(100));
                }
                self.read(gen, 0)
            }
            _ => say(format!("Không có công cụ {}.", short(name, 40))),
        }
    }

    fn typed_now(&self) -> Vec<Value> {
        self.lock().typed.iter().rev().take(6).rev().map(|(l, t)| json!({"label": l, "text": t})).collect()
    }

    fn click(&self, gen: u64, r: &str) -> R<String> {
        let (tab, site) = self.page(gen)?;
        let (doc, f) = self.facts(tab, &site, r)?;
        self.step(format!("Bấm «{}»", short(&f.label(), 60)));
        if f.disabled {
            return say(page_error("disabled"));
        }
        let mut asked = false;
        match policy::click(&f) {
            Verdict::No(why) => return say(format!("Không bấm: {why}.")),
            Verdict::Ask(kind) => {
                if !self.ask(gen, json!({"kind": kind.id(), "site": site, "label": short(&f.label(), 160), "href": f.href, "typed": self.typed_now()}))? {
                    return say(format!("Người dùng không cho bấm «{}». Đừng thử lại hay tìm nút khác làm cùng việc đó; nói họ biết và hỏi muốn làm gì.", short(&f.label(), 60)));
                }
                asked = true;
            }
            Verdict::Go => {}
        }
        // Liên kết sang trang khác: xin phép trang đó trước khi bấm.
        if f.tag == "a" {
            if let Some(to) = policy::site(&f.href) {
                if to != site {
                    self.allow_site(gen, &to, &f.href)?;
                }
            }
        }
        // Trong lúc hỏi, trang có thể đã đổi: xem lại tab, trang và phần tử, phải y như lúc hỏi.
        let (tab2, site2) = self.page(gen)?;
        if tab2 != tab || site2 != site {
            return say("Trang đã đổi trong lúc hỏi. Chưa bấm gì. Đọc lại trang.");
        }
        self.awake(tab, true);
        let before = self.host.active();
        // Trang đang xê dịch (ảnh tải xong, đổi bề rộng...) thì ngắm lại, tối đa vài lần; vẫn không yên thì không bấm.
        let mut ready = None;
        for i in 0..5 {
            if i > 0 {
                std::thread::sleep(Duration::from_millis(150));
            }
            let aim = match self.page_call(tab, &format!("__dwai.aim({},{})", json!(doc), json!(r))) {
                Ok(a) => a,
                Err(e) => {
                    let _ = self.eval(tab, "__dwai.done()");
                    return Err(e);
                }
            };
            let now: Facts = aim.get("facts").cloned().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            if (Facts { url: String::new(), ..now.clone() }) != (Facts { url: String::new(), ..f.clone() }) || policy::site(&now.url).as_deref() != Some(site.as_str()) {
                let _ = self.eval(tab, "__dwai.done()");
                return say(page_error("changed"));
            }
            let (x, y) = (aim.get("x").and_then(|v| v.as_f64()).unwrap_or(-1.0), aim.get("y").and_then(|v| v.as_f64()).unwrap_or(-1.0));
            let _ = self.eval(tab, &format!("__dwai.frame(1,{x},{y})"));
            self.live(gen)?;
            if let Err(e) = self.host.cdp(tab, "Input.dispatchMouseEvent", json!({"type": "mouseMoved", "x": x, "y": y, "button": "none", "clickCount": 0}), INPUT_WAIT) {
                let _ = self.eval(tab, "__dwai.done()");
                return say(format!("Chưa bấm được ({}).", short(&e, 80)));
            }
            std::thread::sleep(Duration::from_millis(40));
            if self.eval(tab, &format!("__dwai.still({x},{y})")).ok().and_then(|v| v.get("ok").and_then(|o| o.as_bool())) == Some(true) {
                ready = Some((x, y));
                break;
            }
        }
        let Some((x, y)) = ready else {
            let _ = self.eval(tab, "__dwai.done()");
            return say("Trang cứ xê dịch nên chưa bấm. Chờ một chút rồi đọc lại trang.");
        };
        self.live(gen)?;
        if asked {
            self.host.allow_download();
        }
        for kind in ["mousePressed", "mouseReleased"] {
            if let Err(e) = self.host.cdp(tab, "Input.dispatchMouseEvent", json!({"type": kind, "x": x, "y": y, "button": "left", "clickCount": 1}), INPUT_WAIT) {
                if kind == "mouseReleased" {
                    return say(DIALOG);
                }
                let _ = self.eval(tab, "__dwai.done()");
                return say(format!("Chưa bấm được ({}).", short(&e, 80)));
            }
        }
        let full = self.after_input(tab, &doc)?;
        self.settle(gen, tab)?;
        // Trang mở tab mới từ cú bấm: chuyển sang tab đó.
        if let Some(n) = self.host.active().filter(|n| Some(*n) != before && *n != tab) {
            if self.host.tab(n).map(|i| i.opener == Some(tab)).unwrap_or(false) {
                let mut j = self.lock();
                j.tab = Some(n);
                j.tabs.push((n, true));
                drop(j);
                self.settle(gen, n)?;
            }
        }
        let note = if full { "" } else { " Nhưng nút chưa nhận trọn cú bấm vì trang đổi giữa chừng, có thể chưa có gì xảy ra." };
        Ok(format!("Đã bấm «{}».{note}\n{}", short(&f.label(), 60), self.read_soft(gen)?))
    }

    /// Đọc trang sau thao tác; đọc không được (chuyển sang trang chưa phép...) thì thao tác vẫn tính là đã làm.
    /// Người dùng gõ ở bảng AI nên trang không có tiêu điểm: báo cho trang là có, nếu không chữ gõ vào sẽ rơi mất.
    fn awake(&self, tab: TabId, on: bool) {
        let _ = self.host.cdp(tab, "Emulation.setFocusEmulationEnabled", json!({"enabled": on}), CDP_WAIT);
    }

    fn read_soft(&self, gen: u64) -> R<String> {
        match self.read(gen, 0) {
            Ok(s) => Ok(s),
            Err(Stop::Say(e)) => Ok(format!("Thao tác đã xong, nhưng chưa đọc được trang: {e}")),
            Err(e) => Err(e),
        }
    }

    /// Sau khi gửi chuột hay phím: chốt trong trang có báo rơi sai chỗ không.
    /// Trả về: phần tử đã nhận trọn một cú bấm (hoặc không còn đó để mà biết).
    fn after_input(&self, tab: TabId, doc: &str) -> R<bool> {
        // Trang đã chuyển thì thế giới cũ mất theo: coi như thao tác đã tới nơi.
        // Hỏi một lần cho cả hai: hỏi rời thì trang có thể chuyển đúng ở giữa và trang mới trả lời thay trang cũ.
        let Ok(g) = self.eval(tab, "__dwai.done()") else { return Ok(true) };
        if g.get("doc").and_then(|d| d.as_str()) != Some(doc) {
            return Ok(true);
        }
        match g.get("bad").and_then(|b| b.as_str()).unwrap_or("") {
            "" if g.get("seen").and_then(|s| s.as_u64()).unwrap_or(0) == 0 => say("Trang không nhận được thao tác (có thể có lớp khác che). Đọc lại trang."),
            "" => Ok(["click", "gone"].iter().any(|k| g.get(*k).and_then(|c| c.as_bool()) == Some(true))),
            _ => say("Trang đổi đúng lúc thao tác nên Deskway đã chặn, chưa có gì xảy ra. Đọc lại trang."),
        }
    }

    /// Chữ sắp đưa sang `site` có thể chứa thứ đọc được ở trang khác: hỏi người dùng trước.
    fn leak_check(&self, gen: u64, site: &str, text: &str, shown: &str) -> R<()> {
        let from: Vec<String> = {
            let j = self.lock();
            if !policy::carries(text, &j.words) {
                return Ok(());
            }
            j.read.iter().filter(|s| *s != site).cloned().collect()
        };
        if from.is_empty() {
            return Ok(());
        }
        if self.ask(gen, json!({"kind": "share", "site": site, "from": from, "text": shown}))? { Ok(()) } else { say(format!("Người dùng không cho đưa chữ này sang {site}.")) }
    }

    fn type_text(&self, gen: u64, r: &str, text: &str, submit: bool, replace: bool) -> R<String> {
        if text.chars().count() > 8000 {
            return say("Chữ quá dài (tối đa 8000 ký tự mỗi lần).");
        }
        let (tab, site) = self.page(gen)?;
        let (doc, f) = self.facts(tab, &site, r)?;
        let label = if f.label().starts_with('(') { "ô nhập".to_string() } else { short(&f.label(), 60) };
        if let Err(why) = policy::type_into(&f) {
            self.step(format!("Không gõ vào «{label}»"));
            return say(format!("Không gõ: {why}."));
        }
        self.step(format!("Gõ «{}» vào «{label}»", short(text, 60)));
        self.leak_check(gen, &site, text, text)?;
        let (tab2, site2) = self.page(gen)?;
        if tab2 != tab || site2 != site {
            return say("Trang đã đổi trong lúc hỏi. Chưa gõ gì. Đọc lại trang.");
        }
        let args = format!("{},{}", json!(doc), json!(r));
        self.awake(tab, true);
        let v = self.page_call(tab, &format!("__dwai.focus({args},{replace})"))?;
        if v.get("set") == Some(&Value::Bool(true)) {
            self.page_call(tab, &format!("__dwai.set({args},{})", json!(text)))?;
        } else if text.is_empty() {
            let _ = self.host.cdp(tab, "Input.dispatchKeyEvent", json!({"type": "keyDown", "key": "Backspace", "code": "Backspace", "windowsVirtualKeyCode": 8, "nativeVirtualKeyCode": 8}), CDP_WAIT);
            let _ = self.host.cdp(tab, "Input.dispatchKeyEvent", json!({"type": "keyUp", "key": "Backspace", "code": "Backspace", "windowsVirtualKeyCode": 8, "nativeVirtualKeyCode": 8}), CDP_WAIT);
            self.after_input(tab, &doc)?;
        } else {
            self.live(gen)?;
            self.host.cdp(tab, "Input.insertText", json!({"text": text}), CDP_WAIT).map_err(|e| Stop::Say(format!("Chưa gõ được ({}).", short(&e, 80))))?;
            self.after_input(tab, &doc)?;
        }
        {
            let mut j = self.lock();
            j.typed.retain(|(l, _)| *l != label || !replace);
            j.typed.push((label.clone(), text.to_string()));
        }
        std::thread::sleep(Duration::from_millis(200));
        let now = self.page_call(tab, &format!("__dwai.value({args})")).ok().and_then(|v| v.get("value").and_then(|x| x.as_str()).map(str::to_string)).unwrap_or_default();
        if !submit {
            return Ok(format!("Đã gõ vào «{label}». Ô đang có: {}", wrap(&site, &now)));
        }
        if let Verdict::Ask(kind) = policy::enter(&f) {
            if !self.ask(gen, json!({"kind": kind.id(), "site": site, "label": format!("Phím Enter ở «{label}»"), "typed": self.typed_now()}))? {
                return say("Đã gõ nhưng người dùng không cho gửi. Đừng thử gửi cách khác; hỏi họ muốn sửa gì.");
            }
        }
        let (tab2, site2) = self.page(gen)?;
        if tab2 != tab || site2 != site {
            return say("Trang đã đổi trong lúc hỏi. Chưa gửi. Đọc lại trang.");
        }
        // Chữ trong ô phải vẫn là chữ người dùng vừa duyệt.
        let still = self.page_call(tab, &format!("__dwai.value({args})"))?.get("value").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if still != now {
            return say("Chữ trong ô đã đổi sau khi gõ. Chưa gửi. Đọc lại trang.");
        }
        self.page_call(tab, &format!("__dwai.focus({args},false)"))?;
        self.live(gen)?;
        let key = |t: &str| {
            let mut p = json!({"type": t, "key": "Enter", "code": "Enter", "windowsVirtualKeyCode": 13, "nativeVirtualKeyCode": 13});
            if t == "keyDown" {
                p["text"] = "\r".into();
            }
            p
        };
        self.host.cdp(tab, "Input.dispatchKeyEvent", key("keyDown"), INPUT_WAIT).map_err(|_| Stop::Say(DIALOG.into()))?;
        let _ = self.host.cdp(tab, "Input.dispatchKeyEvent", key("keyUp"), CDP_WAIT);
        self.after_input(tab, &doc)?;
        self.settle(gen, tab)?;
        Ok(format!("Đã gõ và bấm Enter.\n{}", self.read_soft(gen)?))
    }

    fn select(&self, gen: u64, r: &str, value: &str) -> R<String> {
        let (tab, site) = self.page(gen)?;
        let (doc, f) = self.facts(tab, &site, r)?;
        self.step(format!("Chọn «{}» ở «{}»", short(value, 40), short(&f.label(), 40)));
        let v = self.page_call(tab, &format!("__dwai.select({},{},{})", json!(doc), json!(r), json!(value)))?;
        self.settle(gen, tab)?;
        Ok(format!("Đã chọn «{}».\n{}", v.get("value").and_then(|x| x.as_str()).unwrap_or(""), self.read_soft(gen)?))
    }

    fn open_url(&self, gen: u64, url: &str, new_tab: bool) -> R<String> {
        let u = url.trim();
        let u = if u.contains("://") || u.starts_with("about:") || u.starts_with("javascript:") || u.starts_with("data:") { u.to_string() } else { format!("https://{u}") };
        self.step(format!("Mở {}", short(&u, 80)));
        self.live(gen)?;
        let Some(site) = policy::site(&u) else { return say("Chỉ mở được địa chỉ http hoặc https. Trang của Deskway, file trên máy và tiện ích thì không.") };
        if url::Url::parse(&u).map(|p| !p.username().is_empty() || p.password().is_some()).unwrap_or(true) {
            return say("Địa chỉ có kèm tên đăng nhập, không mở.");
        }
        self.allow_site(gen, &site, &u)?;
        self.leak_check(gen, &site, &policy::url_payload(&u), &u)?;
        if policy::acting_url(&u) && !self.lock().words.contains(&u) && !self.ask(gen, json!({"kind": Kind::Unknown.id(), "site": site, "label": "Mở địa chỉ này", "href": u}))? {
            return say("Người dùng không cho mở địa chỉ này.");
        }
        self.live(gen)?;
        let cur = { let j = self.lock(); j.tab.and_then(|t| j.tabs.iter().find(|(x, _)| *x == t).copied()) };
        // Tab của người dùng đang mở trang khác thì để yên, mở tab mới.
        let reuse = cur.filter(|(t, own)| !new_tab && (*own || self.host.tab(*t).and_then(|i| policy::site(&i.url)).as_deref() == Some(site.as_str()))).map(|(t, _)| t);
        let tab = match reuse {
            Some(t) => {
                self.host.navigate(t, &u);
                t
            }
            None => {
                let Some(t) = self.host.open_tab(&u) else { return say("Không mở được tab mới.") };
                let mut j = self.lock();
                j.tabs.push((t, true));
                j.tab = Some(t);
                t
            }
        };
        self.host.mark(Some(tab));
        self.settle(gen, tab)?;
        self.read(gen, 0)
    }
}

fn spawn(f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name("deskway-ai".into()).stack_size(512 * 1024).spawn(f);
}
