use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use eclipse_gate::risk::{GateConfig, RiskClass};
use eclipse_gate::{Decision, Gate};
use eclipse_intelligenced::provider::{OpenAiCompatConfig, OpenAiCompatProvider, Provider};
use eclipse_intelligenced::{Outcome, Session};

const T0: u64 = 1_000_000;
const UUID: &str = "0f8c6e2a-1b2c-4d5e-8f90-a1b2c3d4e5f6";

struct Stub {
    endpoint: String,
    requests: Arc<Mutex<Vec<String>>>,
    handle: JoinHandle<()>,
}

impl Stub {
    fn start(status: &str, response_body: String) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/v1/chat/completions", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        let response = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
            response_body.len()
        );
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut head = String::new();
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
                head.push_str(&line);
            }
            let len: usize = head
                .lines()
                .find(|l| l.to_ascii_lowercase().starts_with("content-length:"))
                .and_then(|l| l.split(':').nth(1))
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(0);
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            seen.lock()
                .unwrap()
                .push(format!("{head}\r\n{}", String::from_utf8_lossy(&body)));

            // The client may hang up early on oversized/error responses.
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.flush();
        });
        Self { endpoint, requests, handle }
    }

    fn finish(self) -> Vec<String> {
        self.handle.join().unwrap();
        let reqs = self.requests.lock().unwrap().clone();
        reqs
    }
}

fn provider(endpoint: &str) -> OpenAiCompatProvider {
    OpenAiCompatProvider::new(OpenAiCompatConfig::new(endpoint, "test-model", "test-key"))
}

fn chat_reply(content: &str) -> String {
    serde_json::json!({"choices": [{"message": {"role": "assistant", "content": content}}]}).to_string()
}

#[test]
fn request_carries_auth_model_and_prompt() {
    let stub = Stub::start("200 OK", chat_reply(r#"{"message":"ok","proposals":[]}"#));
    let mut p = provider(&stub.endpoint);

    let content = p.respond("read the build log").unwrap();
    assert_eq!(content, r#"{"message":"ok","proposals":[]}"#);

    let reqs = stub.finish();
    assert_eq!(reqs.len(), 1);
    let req = &reqs[0];
    assert!(req.starts_with("POST /v1/chat/completions"));
    assert!(req.contains("Bearer test-key"));
    assert!(req.contains("\"model\":\"test-model\""));
    assert!(req.contains("read the build log"));
    assert!(req.contains("json_object"));
}

#[test]
fn session_runs_the_full_loop_against_a_stub_model() {
    let wire = serde_json::json!({
        "message": "Here you go.",
        "proposals": [{
            "version": 1,
            "id": UUID,
            "action": "fs.read",
            "args": {"path": "/tmp/build.log"},
            "intent": "inspect"
        }]
    })
    .to_string();
    let stub = Stub::start("200 OK", chat_reply(&wire));

    let mut session = Session::new(Gate::new(GateConfig::default()), provider(&stub.endpoint));
    let turn = session.turn("check the log", T0).unwrap();
    assert_eq!(turn.message.as_deref(), Some("Here you go."));
    assert!(matches!(
        &turn.outcomes[0],
        Outcome::Allowed { decision: Decision::AllowAudited, risk: RiskClass::L0, .. }
    ));
    assert_eq!(session.gate.audit().entries().len(), 1);
    stub.finish();
}

#[test]
fn http_errors_map_without_leaking_the_key() {
    let stub = Stub::start("429 Too Many Requests", r#"{"error":"rate limited"}"#.into());
    let err = provider(&stub.endpoint).respond("x").unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("HTTP 429"), "{msg}");
    assert!(msg.contains("rate limited"));
    assert!(!msg.contains("test-key"));
    stub.finish();
}

#[test]
fn missing_content_is_an_error() {
    let stub = Stub::start("200 OK", "{}".into());
    let err = provider(&stub.endpoint).respond("x").unwrap_err();
    assert!(err.to_string().contains("no content"));
    stub.finish();
}

#[test]
fn oversized_response_is_rejected() {
    let stub = Stub::start("200 OK", chat_reply(&"x".repeat(70 * 1024)));
    let err = provider(&stub.endpoint).respond("x").unwrap_err();
    assert!(err.to_string().contains("exceeds"));
    stub.finish();
}