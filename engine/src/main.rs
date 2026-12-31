//! Home Assistant (for astraOS): the line to the home.
//!
//! The first line that comes in says where the home is, `{"url": "http://…:8123"}`; from then on
//! every line is a message of the WebSocket API of Home Assistant, in both directions, as it is.
//! What this program says itself has the key "line": `{"line": "open"}` and
//! `{"line": "closed", "why": "…"}`, after which it ends. It keeps nothing.
use std::io::{BufRead, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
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

/// Sleeps until the home says something, or `wake` does, or the time is over: in a phone this program is awake only
/// when there is something to do.
fn wait(home: i32, wake: &mut UnixStream, ms: i32) {
    let mut l = [home, wake.as_raw_fd()].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
    // SAFETY: two descriptors that are open for as long as this takes
    if unsafe { libc::poll(l.as_mut_ptr(), 2, ms) } > 0 && l[1].revents != 0 {
        let _ = wake.read(&mut [0; 64]);
    }
}

/// Carries messages until one of the two sides ends. `wake` can be read when there is something in `rx`, or it has ended.
fn carry(url: &str, rx: &Receiver<String>, wake: &mut UnixStream) -> Result<(), String> {
    let req = url.into_client_request().map_err(|e| why(&e))?;
    let (mut ws, _) = tungstenite::connect(req).map_err(|e| why(&e))?;
    // Reading waits only a moment, so that what is to be sent is never kept waiting.
    let nap = Some(Duration::from_millis(40));
    let home = match ws.get_ref() {
        MaybeTlsStream::Plain(s) => s,
        MaybeTlsStream::Rustls(s) => &s.sock,
        _ => return Err("no line of this kind".into()),
    };
    let _ = home.set_read_timeout(nap);
    let home = home.as_raw_fd();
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
            Err(Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => wait(home, wake, 5000),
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
    // (Android keeps the authorities that everybody trusts in a place of its own)
    #[cfg(target_os = "android")]
    for d in ["/apex/com.android.conscrypt/cacerts", "/system/etc/security/cacerts"] {
        if std::env::var_os("SSL_CERT_DIR").is_none() && std::path::Path::new(d).is_dir() {
            // SAFETY: there is no other thread yet
            unsafe { std::env::set_var("SSL_CERT_DIR", d) };
        }
    }
    let (tx, rx) = channel();
    let Ok((mut call, mut wake)) = UnixStream::pair() else { std::process::exit(3) };
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines() {
            let Ok(l) = l else { break };
            if !l.trim().is_empty() && tx.send(l).is_err() {
                break;
            }
            let _ = call.write_all(b".");
        }
        // (first the end of the words, then the call: whoever wakes finds it)
        drop(tx);
        drop(call);
    });
    let r = carry(&url, &rx, &mut wake);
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
        let (mut call, mut wake) = UnixStream::pair().unwrap();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            tx.send(r#"{"type":"auth"}"#.to_string()).unwrap();
            call.write_all(b".").unwrap();
            std::thread::sleep(Duration::from_millis(300));
            drop(tx);
        });
        let from = Instant::now();
        assert_eq!(carry(&format!("ws://{at}/api/websocket"), &rx, &mut wake), Ok(()));
        // (it was woken, and did not sleep through both)
        assert!(from.elapsed() < Duration::from_secs(3));
        home.join().unwrap();
    }
}
