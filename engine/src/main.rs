//! Home Assistant (for astraOS): the line to the home.
//!
//! The first line that comes in says where the home is, `{"url": "http://…:8123"}`; from then on
//! every line is a message of the WebSocket API of Home Assistant, in both directions, as it is.
//! What this program says itself has the key "line": `{"line": "open"}` and
//! `{"line": "closed", "why": "…"}`, after which it ends. It keeps nothing.
use std::io::{BufRead, Write};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};
use tungstenite::{Error, Message, client::IntoClientRequest, stream::MaybeTlsStream};

fn say(s: &str) {
    let mut o = std::io::stdout().lock();
    let _ = writeln!(o, "{s}");
    let _ = o.flush();
}

/// Where the WebSocket is, from the address one has in a browser.
fn door(url: &str) -> Option<String> {
    let u = url.trim().trim_end_matches('/');
    let (kind, rest) = u.split_once("://")?;
    let kind = match kind {
        "http" => "ws",
        "https" => "wss",
        _ => return None,
    };
    (!rest.is_empty()).then(|| format!("{kind}://{rest}/api/websocket"))
}

fn why(e: &Error) -> String {
    match e {
        Error::ConnectionClosed | Error::AlreadyClosed => "the home has closed the line".into(),
        Error::Io(e) => e.to_string(),
        Error::Tls(e) => format!("the certificate is not trusted: {e}"),
        Error::Http(r) => format!("the server answers {}", r.status().as_u16()),
        e => e.to_string(),
    }
}

/// Carries messages until one of the two sides ends.
fn carry(url: &str, rx: &Receiver<String>) -> Result<(), String> {
    let req = url.into_client_request().map_err(|e| why(&e))?;
    let (mut ws, _) = tungstenite::connect(req).map_err(|e| why(&e))?;
    // Reading waits only a moment, so that what is to be sent is never kept waiting.
    let nap = Some(Duration::from_millis(40));
    let _ = match ws.get_ref() {
        MaybeTlsStream::Plain(s) => s.set_read_timeout(nap),
        MaybeTlsStream::Rustls(s) => s.sock.set_read_timeout(nap),
        _ => Ok(()),
    };
    say(r#"{"line":"open"}"#);
    let mut heard = Instant::now();
    let mut asked = false;
    loop {
        loop {
            match rx.try_recv() {
                Ok(l) => ws.send(Message::text(l)).map_err(|e| why(&e))?,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    let _ = ws.close(None);
                    let _ = ws.flush();
                    return Ok(());
                }
            }
        }
        match ws.read() {
            Ok(m) => {
                (heard, asked) = (Instant::now(), false);
                match m {
                    // (a message may hold several answers, and never a line break outside of a string)
                    Message::Text(t) => say(&t.replace(['\n', '\r'], " ")),
                    Message::Close(_) => return Err("the home has closed the line".into()),
                    _ => {}
                }
            }
            Err(Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(e) => return Err(why(&e)),
        }
        // A home that has not been heard for a while is asked, and given up if it stays silent.
        let quiet = heard.elapsed().as_secs();
        if quiet > 45 {
            return Err("the home does not answer".into());
        }
        if quiet > 25 && !asked {
            asked = true;
            ws.send(Message::Ping(Vec::new().into())).map_err(|e| why(&e))?;
        }
    }
}

fn main() {
    let mut first = String::new();
    let _ = std::io::stdin().lock().read_line(&mut first);
    let url = serde_json::from_str::<serde_json::Value>(&first).ok().and_then(|v| door(v["url"].as_str()?));
    let Some(url) = url else {
        say(r#"{"line":"closed","why":"this is no address of a home"}"#);
        std::process::exit(2);
    };
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines() {
            let Ok(l) = l else { return };
            if !l.trim().is_empty() && tx.send(l).is_err() {
                return;
            }
        }
    });
    let r = carry(&url, &rx);
    let end = match &r {
        Ok(()) => serde_json::json!({ "line": "closed" }),
        Err(w) => serde_json::json!({ "line": "closed", "why": w }),
    };
    say(&end.to_string());
    std::process::exit(r.is_err() as i32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_door_is_found() {
        assert_eq!(door("http://homeassistant.local:8123/").as_deref(), Some("ws://homeassistant.local:8123/api/websocket"));
        assert_eq!(door("https://home.example.org").as_deref(), Some("wss://home.example.org/api/websocket"));
        assert_eq!(door("ftp://x"), None);
        assert_eq!(door("home"), None);
    }

    #[test]
    fn it_carries_both_ways() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let home = std::thread::spawn(move || {
            let mut ws = tungstenite::accept(l.accept().unwrap().0).unwrap();
            ws.send(Message::text(r#"{"type":"auth_required"}"#)).unwrap();
            let m = ws.read().unwrap();
            assert_eq!(m.to_text().unwrap(), r#"{"type":"auth"}"#);
            while ws.read().is_ok() {}
        });
        let (tx, rx) = channel();
        tx.send(r#"{"type":"auth"}"#.to_string()).unwrap();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(tx);
        });
        assert_eq!(carry(&format!("ws://{at}/api/websocket"), &rx), Ok(()));
        home.join().unwrap();
    }
}
