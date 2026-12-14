//! A stand-in web server on 127.0.0.1 for tests: answers each path with
//! what `answer` says (404 for `None`), and logs the paths asked for.
//! Several connections are served at once, as a real host would. Each
//! body gets an ETag, and a request whose `If-None-Match` sends it back
//! gets a 304 (logged as `<path> 304`).

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

pub fn serve(
    answer: impl Fn(&str) -> Option<Vec<u8>> + Send + Sync + 'static,
) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let log = Arc::new(Mutex::new(Vec::new()));
    let seen = log.clone();
    let answer = Arc::new(answer);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let (seen, answer) = (seen.clone(), answer.clone());
            std::thread::spawn(move || {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                if reader.read_line(&mut line).is_err() {
                    return;
                }
                let mut if_none_match = None;
                loop {
                    let mut h = String::new();
                    if reader.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                    if let Some((k, v)) = h.split_once(':')
                        && k.eq_ignore_ascii_case("if-none-match")
                    {
                        if_none_match = Some(v.trim().to_owned());
                    }
                }
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_owned();
                let (status, body, etag) = match answer(&path) {
                    Some(b) => {
                        let etag = format!("\"{:x}\"", crc(&b));
                        match if_none_match.as_deref() == Some(etag.as_str()) {
                            true => ("304 Not Modified", Vec::new(), etag),
                            false => ("200 OK", b, etag),
                        }
                    }
                    None => ("404 Not Found", b"not found".to_vec(), String::new()),
                };
                seen.lock().unwrap().push(match status.starts_with("304") {
                    true => format!("{path} 304"),
                    false => path.clone(),
                });
                let etag = match etag.is_empty() {
                    true => String::new(),
                    false => format!("ETag: {etag}\r\n"),
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\n{etag}Content-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&body);
            });
        }
    });
    (base, log)
}

/// A stable fingerprint of a body, for its ETag.
fn crc(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf29ce484222325, |h: u64, &x| {
        (h ^ x as u64).wrapping_mul(0x100000001b3)
    })
}
