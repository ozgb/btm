//! The language model that client mods may ask (specs/client-lua.md, section 4.20): a service on the internet, with the player's own key.
use engine_core::play::client::ask::Llm;
use serde_json::{json, Value};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

/// The values of the setting `llm`. The first is the default.
pub const SERVICES: &[&str] = &["off", "groq", "openrouter"];

struct Service {
    name: &'static str,
    url: &'static str,
    /// The model asked when the player names none, and what is sent for it alone: other models refuse some of it.
    model: &'static str,
    with_model: fn() -> Value,
    /// The name of the limit on the answer's tokens, those of a model that thinks first counted.
    limit: &'static str,
}

const GROQ: Service = Service {
    name: "Groq",
    url: "https://api.groq.com/openai/v1/chat/completions",
    model: "openai/gpt-oss-120b",
    with_model: || json!({ "reasoning_effort": "low", "include_reasoning": false }),
    limit: "max_completion_tokens",
};
const OPENROUTER: Service = Service {
    name: "OpenRouter",
    url: "https://openrouter.ai/api/v1/chat/completions",
    model: "openrouter/free",
    with_model: || json!({ "reasoning": { "effort": "low", "exclude": true } }),
    limit: "max_tokens",
};
const MOST_TOKENS: u32 = 1024;
const MOST_BYTES: u64 = 256 << 10;
const WAIT: Duration = Duration::from_secs(30);

pub struct Asker {
    service: Service,
    key: String,
    model: String,
    agent: ureq::Agent,
    answer: Option<Receiver<Option<String>>>,
}

impl Asker {
    /// The service of a value of `llm`, with the player's key; None for `off`. An empty `model` is the service's own choice here.
    pub fn new(service: &str, key: &str, model: &str) -> Result<Option<Asker>, String> {
        let service = match service {
            "groq" => GROQ,
            "openrouter" => OPENROUTER,
            _ => return Ok(None),
        };
        if key.is_empty() {
            return Err(format!("llm: {} needs a key: set llm_key, or BTM_LLM_KEY", service.name));
        }
        if !key.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("llm: the key has a character that none has".to_string());
        }
        Ok(Some(Asker::of(service, key, model, true)))
    }

    fn of(service: Service, key: &str, model: &str, https_only: bool) -> Asker {
        #[allow(deprecated)]
        let tls = ureq::tls::TlsConfig::builder().unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider())).build();
        // no redirect is followed: the key goes to the service alone
        let agent = ureq::Agent::config_builder().tls_config(tls).https_only(https_only).max_redirects(0).user_agent("btm").timeout_global(Some(WAIT)).build().into();
        Asker { service, key: key.to_string(), model: model.to_string(), agent, answer: None }
    }

    fn body(&self, instructions: &str, question: &str) -> Value {
        let own = self.model.is_empty();
        let mut b = if own { (self.service.with_model)() } else { json!({}) };
        b["model"] = json!(if own { self.service.model } else { &self.model });
        b["messages"] = json!([{ "role": "system", "content": instructions }, { "role": "user", "content": question }]);
        b[self.service.limit] = json!(MOST_TOKENS);
        b
    }
}

fn post(agent: &ureq::Agent, url: &str, key: &str, body: &str) -> Result<String, String> {
    let sent = agent.post(url).header("Authorization", format!("Bearer {key}")).content_type("application/json").send(body);
    let mut came = sent.map_err(|e| match e {
        ureq::Error::StatusCode(401 | 403) => "it doesn't take the key".to_string(),
        ureq::Error::StatusCode(402) => "the account has no credit".to_string(),
        ureq::Error::StatusCode(429) => "the account's limit of requests is reached".to_string(),
        e => e.to_string(),
    })?;
    let text = came.body_mut().with_config().limit(MOST_BYTES).read_to_string().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|_| "its answer is no JSON".to_string())?;
    let answer = v["choices"][0]["message"]["content"].as_str().map(str::trim).filter(|t| !t.is_empty());
    answer.map(str::to_string).ok_or_else(|| "its answer is empty".to_string())
}

impl Llm for Asker {
    fn service(&self) -> &str {
        self.service.name
    }

    fn ask(&mut self, instructions: String, question: String) {
        let (tx, rx) = channel();
        let (agent, url, key, name) = (self.agent.clone(), self.service.url, self.key.clone(), self.service.name);
        let body = self.body(&instructions, &question).to_string();
        self.answer = Some(rx);
        // a thread that can't start drops `tx`, which counts as no answer
        let _ = std::thread::Builder::new().name("llm".to_string()).spawn(move || {
            let came = post(&agent, url, &key, &body);
            if let Err(e) = &came {
                eprintln!("btm-playtest: llm: {name}: {e}");
            }
            let _ = tx.send(came.ok());
        });
    }

    fn answer(&mut self) -> Option<Option<String>> {
        let came = match self.answer.as_ref()?.try_recv() {
            Ok(a) => a,
            Err(TryRecvError::Disconnected) => None,
            Err(TryRecvError::Empty) => return None,
        };
        self.answer = None;
        Some(came)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// A service here that gives `status` and `body` once, and what it was sent.
    fn asked(service: Service, model: &str, status: &str, body: &str) -> (Option<String>, String) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url: &'static str = Box::leak(format!("http://{}/v1", l.local_addr().unwrap()).into_boxed_str());
        let reply = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let serves = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let (mut got, mut buf) = (Vec::new(), [0; 4096]);
            loop {
                let n = s.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).into_owned();
                let head = text.find("\r\n\r\n").map(|i| i + 4);
                let length = text.to_ascii_lowercase().lines().find_map(|l| l.strip_prefix("content-length: ").and_then(|n| n.trim().parse::<usize>().ok()));
                if n == 0 || head.zip(length).is_some_and(|(h, n)| got.len() >= h + n) {
                    s.write_all(reply.as_bytes()).unwrap();
                    return text;
                }
            }
        });
        let mut a = Asker::of(Service { url, ..service }, "a-key", model, false);
        assert_eq!(a.answer(), None);
        a.ask("Be brief.".to_string(), "Hello \"Dan\"\u{e9}".to_string());
        let came = loop {
            match a.answer() {
                Some(c) => break c,
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        };
        assert_eq!(a.answer(), None);
        (came, serves.join().unwrap())
    }

    #[test]
    fn a_question_goes_out_with_the_key_and_the_answer_comes_back() {
        let ok = r#"{"choices":[{"message":{"role":"assistant","content":" Nice base. \n"}}]}"#;
        for (service, model, wants) in [(GROQ, "", "openai/gpt-oss-120b"), (OPENROUTER, "", "openrouter/free"), (GROQ, "other/model", "other/model")] {
            let limit = service.limit;
            let (came, sent) = asked(service, model, "200 OK", ok);
            assert_eq!(came.as_deref(), Some("Nice base."));
            assert!(sent.starts_with("POST /v1 ") && sent.to_ascii_lowercase().contains("authorization: bearer a-key\r\n"), "{sent}");
            let v: Value = serde_json::from_str(sent.split("\r\n\r\n").nth(1).unwrap()).unwrap();
            assert_eq!((v["model"].as_str(), v[limit].as_u64()), (Some(wants), Some(MOST_TOKENS as u64)));
            assert_eq!(v["messages"], json!([{ "role": "system", "content": "Be brief." }, { "role": "user", "content": "Hello \"Dan\"\u{e9}" }]));
            // what only the model of btm's choice is known to take
            assert_eq!(v.get("reasoning").or(v.get("reasoning_effort")).is_some(), model.is_empty());
        }
    }

    #[test]
    fn a_question_that_fails_gets_no_answer() {
        for (status, body) in [("401 No", "{}"), ("429 Later", "{}"), ("302 There\r\nLocation: http://127.0.0.1:1/", ""), ("200 OK", "no json"), ("200 OK", "{}"), ("200 OK", r#"{"choices":[{"message":{"content":""}}]}"#)] {
            assert_eq!(asked(GROQ, "", status, body).0, None, "{status} {body}");
        }
    }

    #[test]
    fn a_service_needs_a_key() {
        assert!(Asker::new("off", "", "").unwrap().is_none());
        assert!(Asker::new("groq", "", "").is_err() && Asker::new("groq", "a key\n", "").is_err());
        for (value, name) in SERVICES[1..].iter().zip(["Groq", "OpenRouter"]) {
            let a = Asker::new(value, "k", "").unwrap().unwrap();
            assert_eq!(a.service(), name);
            assert!(a.service.url.starts_with("https://"));
        }
    }
}
