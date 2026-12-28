//! Gửi yêu cầu tới địa chỉ AI đã đặt. Khoá chỉ được gắn vào ở đây, và chỉ gửi tới đúng địa chỉ đó
//! (không đi theo chuyển hướng). Nội dung và khoá không ghi vào nhật ký.

use super::store::{is_loopback, Config};
use serde_json::Value;
use std::time::Duration;

fn agent(url: &str, secs: u64) -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let host = url::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    let mut b = ureq::Agent::config_builder()
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build())
        .timeout_global(Some(Duration::from_secs(secs)))
        .timeout_connect(Some(Duration::from_secs(15)))
        .max_redirects(0)
        .http_status_as_error(false);
    if is_loopback(&host) {
        b = b.proxy(None);
    }
    b.build().into()
}

fn model_ok(m: &str) -> bool {
    !m.is_empty() && m.len() < 200 && m.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:/@".contains(c)) && !m.contains("..")
}

/// Bỏ khoá khỏi thông báo lỗi (có máy chủ chép lại khoá trong câu báo lỗi).
fn scrub(text: &str, key: &str) -> String {
    let mut t = if key.len() >= 6 { text.replace(key, "…") } else { text.to_string() };
    // Có hãng in lại đầu và cuối khoá ("sk-abc***xyz").
    if key.len() >= 12 {
        t = t.replace(&key[..key.char_indices().nth(8).map(|x| x.0).unwrap_or(key.len())], "…");
    }
    t
}

fn call(url: &str, cfg: &Config, key: Option<&str>, body: Option<&Value>, secs: u64) -> Result<Value, String> {
    let ag = agent(url, secs);
    let mut heads: Vec<(&str, String)> = vec![];
    match cfg.provider.as_str() {
        "anthropic" => {
            heads.push(("anthropic-version", "2026-10-21".into()));
            if let Some(k) = key {
                heads.push(("x-api-key", k.into()));
            }
        }
        "gemini" => {
            if let Some(k) = key {
                heads.push(("x-goog-api-key", k.into()));
            }
        }
        _ => {
            if let Some(k) = key {
                heads.push(("authorization", format!("Bearer {k}")));
            }
        }
    }
    let res = match body {
        Some(b) => {
            let mut r = ag.post(url).header("content-type", "application/json");
            for (k, v) in &heads {
                r = r.header(*k, v);
            }
            r.send(serde_json::to_vec(b).map_err(|e| e.to_string())?.as_slice())
        }
        None => {
            let mut r = ag.get(url);
            for (k, v) in &heads {
                r = r.header(*k, v);
            }
            r.call()
        }
    };
    let k = key.unwrap_or("");
    let mut res = res.map_err(|e| format!("Không nối được tới {}: {}", cfg.target(), scrub(&e.to_string(), k)))?;
    let status = res.status().as_u16();
    let bytes = res.body_mut().with_config().limit(16 << 20).read_to_vec().map_err(|e| format!("Đang nhận trả lời thì đứt: {e}"))?;
    let v: Option<Value> = serde_json::from_slice(&bytes).ok();
    if !(200..300).contains(&status) {
        let detail = v
            .as_ref()
            .and_then(|v| v.pointer("/error/message").or_else(|| v.pointer("/0/error/message")).or_else(|| v.get("message")).or_else(|| v.get("error")))
            .and_then(|m| m.as_str())
            .map(|m| m.chars().take(300).collect::<String>())
            .unwrap_or_default();
        let head = match status {
            300..=399 => "Địa chỉ AI chuyển hướng sang chỗ khác, Deskway không gửi khoá theo".to_string(),
            401 | 403 => "Khoá API không được chấp nhận".to_string(),
            404 => "Không thấy mô hình hoặc địa chỉ này".to_string(),
            429 => "Hết lượt hoặc gọi quá nhanh".to_string(),
            500..=599 => format!("Máy chủ AI đang lỗi ({status})"),
            _ => format!("Máy chủ AI từ chối ({status})"),
        };
        return Err(if detail.is_empty() { format!("{head}.") } else { format!("{head}: {}", scrub(&detail, k)) });
    }
    v.ok_or_else(|| "Máy chủ AI trả lời không đúng dạng JSON. Bạn xem lại địa chỉ và kiểu API.".into())
}

/// Hỏi mô hình. `body` do gói AI dựng theo kiểu của từng hãng; tên mô hình do Deskway đặt theo cài đặt.
pub fn ask(cfg: &Config, key: Option<&str>, mut body: Value) -> Result<Value, String> {
    if !model_ok(&cfg.model) {
        return Err("Chưa chọn mô hình AI.".into());
    }
    let base = cfg.base_url();
    let url = match cfg.provider.as_str() {
        "anthropic" => format!("{base}/v1/messages"),
        "gemini" => format!("{base}/v1beta/models/{}:generateContent", cfg.model.trim_start_matches("models/")),
        _ => format!("{base}/chat/completions"),
    };
    let Some(o) = body.as_object_mut() else { return Err("Yêu cầu không đúng dạng.".into()) };
    if cfg.provider != "gemini" {
        o.insert("model".into(), cfg.model.clone().into());
        o.insert("stream".into(), false.into());
    }
    call(&url, cfg, key, Some(&body), 300)
}

/// Danh sách mô hình của địa chỉ này.
pub fn models(cfg: &Config, key: Option<&str>) -> Result<Vec<String>, String> {
    let base = cfg.base_url();
    let url = match cfg.provider.as_str() {
        "anthropic" => format!("{base}/v1/models?limit=100"),
        "gemini" => format!("{base}/v1beta/models?pageSize=200"),
        _ => format!("{base}/models"),
    };
    let v = call(&url, cfg, key, None, 30)?;
    let list = v.get("data").or_else(|| v.get("models")).and_then(|d| d.as_array()).cloned().unwrap_or_default();
    let mut out: Vec<String> = list
        .iter()
        .filter(|m| cfg.provider != "gemini" || m.get("supportedGenerationMethods").and_then(|a| a.as_array()).map(|a| a.iter().any(|x| x == "generateContent")).unwrap_or(true))
        .filter_map(|m| m.get("id").or_else(|| m.get("name")).and_then(|x| x.as_str()))
        .map(|m| m.trim_start_matches("models/").to_string())
        .filter(|m| model_ok(m))
        .collect();
    if cfg.provider != "anthropic" {
        out.sort();
    }
    out.dedup();
    out.truncate(400);
    Ok(out)
}

/// Số token một lần hỏi đã dùng, đọc từ trả lời của cả ba kiểu; máy chủ không báo thì ước theo độ dài.
pub fn used_tokens(v: &Value, body_len: usize) -> u64 {
    let g = |p: &str| v.pointer(p).and_then(|x| x.as_u64()).unwrap_or(0);
    let n = if v.pointer("/usageMetadata/totalTokenCount").is_some() {
        g("/usageMetadata/totalTokenCount")
    } else if v.pointer("/usage/total_tokens").is_some() {
        g("/usage/total_tokens")
    } else {
        g("/usage/input_tokens") + g("/usage/output_tokens") + g("/usage/cache_creation_input_tokens") + g("/usage/cache_read_input_tokens") + g("/usage/prompt_tokens") + g("/usage/completion_tokens")
    };
    if n > 0 { n } else { ((body_len + v.to_string().len()) / 4) as u64 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn counts_tokens() {
        assert_eq!(used_tokens(&json!({"usage": {"total_tokens": 12}}), 0), 12);
        assert_eq!(used_tokens(&json!({"usage": {"input_tokens": 5, "output_tokens": 6, "cache_read_input_tokens": 100}}), 0), 111);
        assert_eq!(used_tokens(&json!({"usageMetadata": {"totalTokenCount": 9}}), 0), 9);
        assert!(used_tokens(&json!({"x": 1}), 4000) >= 1000);
    }

    #[test]
    fn hides_key_in_errors() {
        let k = "sk-abcdefgh12345678";
        assert!(!scrub("Incorrect API key provided: sk-abcdefgh12345678", k).contains("abcdefgh1"));
        assert!(!scrub("Incorrect API key provided: sk-abcde****5678", k).contains("sk-abcde"));
        assert!(model_ok("qwen/qwen3:latest") && !model_ok("a b") && !model_ok("../x"));
    }
}
