//! Files given to and taken from the phones and computers around over a
//! plain browser: the recovery serves a page, a file's name sits in the
//! address, and anything with a browser can send a file or take one without
//! installing anything.

use anyhow::{bail, Context, Result};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// How much is read and written at a time.
const CHUNK: usize = 64 << 10;

/// The most a request line and its headers may be, so a strange client
/// cannot fill memory.
const HEAD: usize = 16 << 10;

/// Files shared from a folder, over a port, with any browser that can reach
/// it.
pub struct Server {
    listener: TcpListener,
    root: PathBuf,
}

impl Server {
    /// Share what `root` holds, on `port`: 0 lets the system choose one, and
    /// [`Server::port`] tells which.
    pub fn open(root: impl Into<PathBuf>, port: u16) -> Result<Server> {
        let root = root.into();
        fs::create_dir_all(&root).with_context(|| format!("make {}", root.display()))?;
        let listener = TcpListener::bind(("0.0.0.0", port)).with_context(|| format!("share files on port {port}"))?;
        Ok(Server { listener, root })
    }

    /// The port the page is on.
    pub fn port(&self) -> Result<u16> {
        Ok(self.listener.local_addr().context("read the port shared on")?.port())
    }

    /// Answer whoever connects until `stop` is set.
    pub fn serve(&self, stop: &AtomicBool) -> Result<()> {
        self.listener.set_nonblocking(true).context("watch for connections")?;
        while !stop.load(Ordering::Relaxed) {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    // One client at a time: a page with a few files on it is
                    // worth more than many at once, and a phone shares with
                    // whoever is beside it.
                    let _ = self.answer(stream);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(std::time::Duration::from_millis(20)),
                Err(e) => return Err(e).context("accept a connection"),
            }
        }
        Ok(())
    }

    /// Answer one request: the page, a file, or a file being given.
    fn answer(&self, mut stream: TcpStream) -> Result<()> {
        stream.set_nonblocking(false).ok();
        let mut reader = BufReader::new(stream.try_clone().context("read the request")?);
        let mut line = String::new();
        read_line(&mut reader, &mut line)?;
        let mut parts = line.split_whitespace();
        let (method, target) = match (parts.next(), parts.next()) {
            (Some(method), Some(target)) => (method.to_string(), target.to_string()),
            _ => return reply(&mut stream, 400, "text/plain", b"a request needs a method and an address"),
        };
        let mut length = 0u64;
        let mut header = String::new();
        let mut held = line.len();
        loop {
            header.clear();
            read_line(&mut reader, &mut header)?;
            held += header.len();
            if held > HEAD {
                return reply(&mut stream, 431, "text/plain", b"the request's headers are too long");
            }
            if header == "\r\n" || header.is_empty() {
                break;
            }
            let lower = header.to_lowercase();
            if let Some(value) = lower.strip_prefix("content-length:") {
                length = value.trim().parse().unwrap_or(0);
            }
        }
        let path = Path::new(target.split('?').next().unwrap_or("/"));
        match (method.as_str(), path.to_str().unwrap_or("/")) {
            ("GET", "/") => self.page(&mut stream),
            ("GET", _) => self.give(path, &mut stream),
            ("PUT", _) => self.take(path, length, &mut reader, &mut stream),
            _ => reply(&mut stream, 405, "text/plain", b"only a page, a file, or a file being given"),
        }
    }

    /// The page: what the folder holds, and a way to add to it.
    fn page(&self, stream: &mut TcpStream) -> Result<()> {
        let mut names: Vec<String> = fs::read_dir(&self.root)
            .with_context(|| format!("read {}", self.root.display()))?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().map(|t| t.is_file()).unwrap_or(false))
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        names.sort();
        let mut rows = String::new();
        for name in &names {
            let length = fs::metadata(self.root.join(name)).map(|m| m.len()).unwrap_or(0);
            rows.push_str(&format!(
                "<li><a href=\"/f/{}\">{}</a> <span>{}</span></li>\n",
                encode(name),
                escape(name),
                size(length)
            ));
        }
        let page = format!(
            r#"<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Skyward 传文件</title>
<style>
body{{font-family:system-ui,sans-serif;margin:0;padding:24px;background:#f5f5f7;color:#1c1c1e}}
h1{{font-size:20px;margin:0 0 16px}}
.card{{background:#fff;border-radius:16px;padding:16px;margin-bottom:16px}}
li{{margin:8px 0;list-style:none}} a{{color:#0a84ff;text-decoration:none}}
span{{color:#8e8e93;font-size:13px;margin-left:8px}}
button{{font:inherit;padding:10px 18px;border-radius:10px;border:0;background:#0a84ff;color:#fff}}
#state{{color:#8e8e93;font-size:13px;margin-top:8px}}
</style></head><body>
<h1>Skyward 传文件</h1>
<div class="card"><input type="file" id="pick" multiple><button id="send">发送到手机</button><div id="state"></div></div>
<div class="card"><ul>{rows}</ul></div>
<script>
document.getElementById('send').onclick=async()=>{{
  const files=document.getElementById('pick').files, state=document.getElementById('state');
  for (const f of files) {{
    state.textContent='正在发送 '+f.name+'…';
    const r=await fetch('/f/'+encodeURIComponent(f.name),{{method:'PUT',body:f}});
    state.textContent = r.ok ? '已发送 '+f.name : '发送失败 '+f.name+'（'+r.status+'）';
  }}
  if (files.length) location.reload();
}};
</script></body></html>"#,
            rows = rows
        );
        reply(stream, 200, "text/html; charset=utf-8", page.as_bytes())
    }

    /// A file in the folder, as it stands.
    fn give(&self, path: &Path, stream: &mut TcpStream) -> Result<()> {
        let name = match name_of(path) {
            Some(name) => name,
            None => return reply(stream, 404, "text/plain", b"no such file"),
        };
        let whole = self.root.join(&name);
        let mut file = match fs::File::open(&whole) {
            Ok(file) => file,
            Err(_) => return reply(stream, 404, "text/plain", b"no such file"),
        };
        let length = file.metadata().map(|m| m.len()).unwrap_or(0);
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {length}\r\nContent-Disposition: attachment; filename*=UTF-8''{}\r\nConnection: close\r\n\r\n", encode(&name))?;
        let mut buf = vec![0u8; CHUNK];
        loop {
            let n = file.read(&mut buf).context("read the file shared")?;
            if n == 0 {
                break;
            }
            stream.write_all(&buf[..n]).context("send the file shared")?;
        }
        Ok(())
    }

    /// A file given to the folder, named as the address says.
    fn take(&self, path: &Path, length: u64, reader: &mut impl Read, stream: &mut TcpStream) -> Result<()> {
        let name = match name_of(path) {
            Some(name) => name,
            None => return reply(stream, 400, "text/plain", b"a file is named in its address, and nothing else"),
        };
        if length == 0 {
            return reply(stream, 411, "text/plain", b"the file given says no length");
        }
        let room = skyward_block::mount::space(&self.root).with_context(|| format!("read the free space of {}", self.root.display()))?.available;
        if length > room {
            return reply(stream, 507, "text/plain", b"there is not room for that");
        }
        let at = self.root.join(&name);
        let part = self.root.join(format!(".{name}.part"));
        let mut file = fs::File::create(&part).with_context(|| format!("make {}", part.display()))?;
        let mut left = length;
        let mut buf = vec![0u8; CHUNK];
        while left > 0 {
            let want = (left as usize).min(buf.len());
            let n = reader.read(&mut buf[..want]).context("read the file given")?;
            if n == 0 {
                bail!("the file given stopped at {} of {length} bytes", length - left);
            }
            file.write_all(&buf[..n]).with_context(|| format!("write {}", part.display()))?;
            left -= n as u64;
        }
        file.sync_all().with_context(|| format!("write {} through", part.display()))?;
        drop(file);
        fs::rename(&part, &at).with_context(|| format!("name {} {}", part.display(), at.display()))?;
        reply(stream, 200, "text/plain", b"taken")
    }
}

/// The file a request's address names: the part after `/f/`, with anything
/// that would lead out of the folder refused.
fn name_of(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    let name = text.strip_prefix("/f/")?;
    let name = decode(name)?;
    let ok = !name.is_empty() && name != "." && name != ".." && !name.contains('/') && !name.contains('\\') && !name.contains('\0');
    ok.then_some(name)
}

/// Read a line of a request, in the whole of it.
fn read_line(reader: &mut impl BufRead, line: &mut String) -> Result<()> {
    line.clear();
    let mut buf = Vec::new();
    let n = reader.take(HEAD as u64).read_until(b'\n', &mut buf).context("read a line of the request")?;
    if n == 0 {
        bail!("the request ended");
    }
    *line = String::from_utf8_lossy(&buf).into_owned();
    Ok(())
}

/// Answer with a status and a body, and close.
fn reply(stream: &mut TcpStream, status: u16, kind: &str, body: &[u8]) -> Result<()> {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        411 => "Length Required",
        431 => "Request Header Fields Too Large",
        507 => "Insufficient Storage",
        _ => "No",
    };
    write!(stream, "HTTP/1.1 {status} {reason}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len())?;
    stream.write_all(body).context("answer")?;
    Ok(())
}

/// A name as an address holds it: everything but the letters and digits
/// that need no escape given as `%` and its byte in hex.
fn encode(name: &str) -> String {
    let mut out = String::new();
    for byte in name.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// A name an address holds, given back. None when it is not whole.
fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = text.get(at + 1..at + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// A name safe to put in a page.
fn escape(name: &str) -> String {
    name.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A length as a page shows it: bytes, or a larger unit.
fn size(bytes: u64) -> String {
    match bytes {
        b if b < 1024 => format!("{b} B"),
        b if b < 1024 * 1024 => format!("{:.1} KB", b as f64 / 1024.0),
        b if b < 1024 * 1024 * 1024 => format!("{:.1} MB", b as f64 / (1024.0 * 1024.0)),
        b => format!("{:.2} GB", b as f64 / (1024.0 * 1024.0 * 1024.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("skyward-share-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A server sharing `dir`, running until the flag it gives is set.
    fn serve(dir: &Path) -> (String, std::sync::Arc<AtomicBool>, std::thread::JoinHandle<()>) {
        let server = Server::open(dir, 0).unwrap();
        let port = server.port().unwrap();
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let flag = std::sync::Arc::clone(&stop);
        let held = std::thread::spawn(move || server.serve(&flag).unwrap());
        (format!("http://127.0.0.1:{port}"), stop, held)
    }

    #[test]
    fn a_name_is_escaped_for_an_address_and_given_back() {
        assert_eq!(encode("一个 文件.zip"), "%E4%B8%80%E4%B8%AA%20%E6%96%87%E4%BB%B6.zip");
        assert_eq!(decode(&encode("一个 文件.zip")).unwrap(), "一个 文件.zip");
        assert_eq!(decode("%E4%B8%AD"), Some("中".into()));
        assert_eq!(decode("%E4%B8"), None, "half a character");
        assert_eq!(decode("%zz"), None);
    }

    #[test]
    fn an_address_cannot_lead_out_of_the_folder() {
        assert_eq!(name_of(Path::new("/f/a.zip")), Some("a.zip".into()));
        assert_eq!(name_of(Path::new("/f/%2E%2E%2Fetc%2Fpasswd")), None, "a name with a slash in it");
        assert_eq!(name_of(Path::new("/f/../etc/passwd")), None);
        assert_eq!(name_of(Path::new("/f/a%5Cb")), None, "a backslash");
        assert_eq!(name_of(Path::new("/f/")), None);
        assert_eq!(name_of(Path::new("/elsewhere/a.zip")), None);
    }

    #[test]
    fn a_file_given_is_a_file_offered() {
        let dir = place("roundtrip");
        let (url, stop, held) = serve(&dir);
        let agent = crate::http::agent(Default::default());
        let body = vec![9u8; 200 << 10];
        let sent = agent.put(&format!("{url}/f/%E4%B8%AD%E6%96%87.zip")).header("Content-Length", &body.len().to_string()).send(&body[..]);
        assert_eq!(sent.unwrap().status().as_u16(), 200);
        assert_eq!(fs::read(dir.join("中文.zip")).unwrap(), body, "the file under the name the address gave");
        let page = agent.get(&url).call().unwrap();
        let mut text = String::new();
        page.into_body().into_reader().read_to_string(&mut text).unwrap();
        assert!(text.contains("中文.zip"), "the page lists it: {text}");
        let got = agent.get(&format!("{url}/f/%E4%B8%AD%E6%96%87.zip")).call().unwrap();
        let mut back = Vec::new();
        got.into_body().into_reader().read_to_end(&mut back).unwrap();
        assert_eq!(back, body, "and gives it back whole");
        stop.store(true, Ordering::Relaxed);
        held.join().unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_address_that_leads_out_is_refused() {
        let dir = place("escape");
        let (url, stop, held) = serve(&dir);
        let agent = crate::http::agent(Default::default());
        let answer = agent.get(&format!("{url}/f/%2E%2E%2Fpasswd")).call().unwrap();
        assert_eq!(answer.status().as_u16(), 404, "a name with a slash in it is not a file here");
        let given = agent.put(&format!("{url}/f/%2E%2E%2Fpasswd")).header("Content-Length", "3").send(&b"abc"[..]).unwrap();
        assert_eq!(given.status().as_u16(), 400, "and cannot be given");
        assert!(!dir.parent().unwrap().join("passwd").exists());
        stop.store(true, Ordering::Relaxed);
        held.join().unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_length_is_shown_in_the_largest_unit_that_fits() {
        assert_eq!(size(512), "512 B");
        assert_eq!(size(2048), "2.0 KB");
        assert_eq!(size(5 << 20), "5.0 MB");
        assert_eq!(size(3 << 30), "3.00 GB");
    }
}
