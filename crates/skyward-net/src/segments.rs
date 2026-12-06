//! Taking a file in several pieces at once: the server is asked whether it
//! will send from the middle, the file is cut into as many pieces as asked,
//! each is fetched over its own connection into a part of its own, and the
//! parts are joined once every one is whole. What a dropped connection left
//! is asked for from where it stopped.

use anyhow::{bail, Context, Result};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

/// How much is read and written at a time.
const CHUNK: usize = 256 << 10;

/// Below this a file is taken over one connection: the pieces would cost
/// more in connections than they save in time.
const LEAST: u64 = 4 << 20;

/// The most pieces a file is cut into, however many are asked for.
const MOST: u64 = 16;

/// A file in pieces, as far as it has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// The pieces are being taken; `done` counts what all of them hold.
    Downloading { done: u64, total: u64 },
    /// The pieces are whole and are being joined into the file.
    Joining { done: u64, total: u64 },
}

/// Where a piece is kept until the file is whole: the file's own name with
/// the piece's number behind it, and a part.
pub fn piece(path: &Path, number: u64) -> PathBuf {
    let mut name = path.file_name().expect("a download has a name").to_os_string();
    name.push(format!(".piece{number}.part"));
    path.with_file_name(name)
}

/// The file's path until it is whole.
fn whole_part(path: &Path) -> PathBuf {
    let mut name = path.file_name().expect("a download has a name").to_os_string();
    name.push(".part");
    path.with_file_name(name)
}

/// What the server says of the file: how long it is, and whether it will
/// send from the middle.
struct Offer {
    total: u64,
    pieces: bool,
}

/// Ask the server how long the file is and whether it will send from the
/// middle. A server that will not say how long it is, or will not be asked,
/// gets one connection for the whole of it.
fn ask(agent: &ureq::Agent, url: &str) -> Result<Offer> {
    let head = agent.head(url).call().context("ask the server about the file")?;
    let status = head.status().as_u16();
    if !(200..300).contains(&status) {
        bail!(crate::download::Refused(status));
    }
    let headers = head.headers();
    let total = crate::download::content_length(headers);
    let ranges = headers
        .get("accept-ranges")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("bytes"))
        .unwrap_or(false);
    match total {
        Some(total) if ranges => Ok(Offer { total, pieces: true }),
        Some(total) => Ok(Offer { total, pieces: false }),
        None => Ok(Offer { total: 0, pieces: false }),
    }
}

/// Take `url` into `path`, as many pieces at once as `pieces` asks for,
/// carrying on from what an earlier take left. `stop` ends it early and
/// leaves the pieces where they are, to be carried on from.
pub fn fetch(agent: &ureq::Agent, url: &str, path: &Path, pieces: u64, stop: &Arc<AtomicBool>, progress: &mut dyn FnMut(Progress)) -> Result<()> {
    let dir = path.parent().context("a download's path is in a folder")?;
    fs::create_dir_all(dir).with_context(|| format!("make {}", dir.display()))?;
    let offer = ask(agent, url)?;
    let count = pieces.clamp(1, MOST);
    if !offer.pieces || offer.total < LEAST || count < 2 {
        return stream(agent, url, path, offer.total, stop, progress);
    }
    segmented(agent, url, path, offer.total, count, stop, progress)
}

/// The whole file over one connection, from where an earlier take stopped.
fn stream(agent: &ureq::Agent, url: &str, path: &Path, total: u64, stop: &AtomicBool, progress: &mut dyn FnMut(Progress)) -> Result<()> {
    let part = whole_part(path);
    let mut file = OpenOptions::new().create(true).read(true).append(true).open(&part).with_context(|| format!("open {}", part.display()))?;
    let mut have = file.metadata().with_context(|| format!("read {}", part.display()))?.len();
    if total > 0 && have > total {
        file.set_len(0).with_context(|| format!("empty {}", part.display()))?;
        have = 0;
    }
    if total > 0 {
        let dir = path.parent().expect("a path has a folder");
        let room = skyward_block::mount::space(dir).with_context(|| format!("read the free space of {}", dir.display()))?.available;
        if total - have > room {
            bail!(crate::download::NoRoom { needed: total - have, free: room });
        }
    }
    let mut asked = agent.get(url);
    if have > 0 {
        asked = asked.header("Range", format!("bytes={have}-"));
    }
    let mut response = asked.call().context("start the download")?;
    match response.status().as_u16() {
        200 if have > 0 => {
            file.set_len(0).with_context(|| format!("empty {}", part.display()))?;
            have = 0;
        }
        206 | 200 => {}
        status => bail!(crate::download::Refused(status)),
    }
    let mut body = response.body_mut().with_config().limit(u64::MAX).reader();
    let mut buf = vec![0u8; CHUNK];
    let mut done = have;
    progress(Progress::Downloading { done, total: total.max(done) });
    loop {
        if stop.load(Ordering::Relaxed) {
            bail!(crate::Stopped);
        }
        let n = body.read(&mut buf).context("download the file")?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).with_context(|| format!("write {}", part.display()))?;
        done += n as u64;
        progress(Progress::Downloading { done, total: total.max(done) });
    }
    file.sync_all().with_context(|| format!("write {} through", part.display()))?;
    drop(file);
    if total > 0 && done != total {
        bail!("the server sent {done} of {total} bytes");
    }
    fs::rename(&part, path).with_context(|| format!("name {} {}", part.display(), path.display()))
}

/// Where each piece starts and ends, and what it already holds.
struct Piece {
    from: u64,
    to: u64,
    at: PathBuf,
    held: u64,
}

impl Piece {
    /// How many bytes the piece is.
    fn len(&self) -> u64 {
        self.to - self.from
    }

    /// Whether it is whole.
    fn whole(&self) -> bool {
        self.held == self.len()
    }
}

/// The file cut into `count` pieces, each over its own connection.
fn segmented(agent: &ureq::Agent, url: &str, path: &Path, total: u64, count: u64, stop: &Arc<AtomicBool>, progress: &mut dyn FnMut(Progress)) -> Result<()> {
    let dir = path.parent().expect("a path has a folder");
    let room = skyward_block::mount::space(dir).with_context(|| format!("read the free space of {}", dir.display()))?.available;
    let base = total / count;
    let rest = total % count;
    let mut pieces = Vec::new();
    for number in 0..count {
        let from = base * number + rest.min(number);
        let to = from + base + u64::from(number < rest);
        let at = piece(path, number);
        let held = match fs::metadata(&at) {
            Ok(m) => m.len().min(to - from),
            Err(_) => 0,
        };
        pieces.push(Piece { from, to, at, held });
    }
    let whole: u64 = pieces.iter().map(Piece::len).sum();
    let have: u64 = pieces.iter().map(|p| p.held).sum();
    if whole - have > room {
        bail!(crate::download::NoRoom { needed: whole - have, free: room });
    }
    if have == whole {
        return join(path, &pieces, stop, progress);
    }
    progress(Progress::Downloading { done: have, total: whole });
    let done = Arc::new(AtomicU64::new(have));
    let mut running = Vec::new();
    for piece in &pieces {
        if piece.whole() {
            continue;
        }
        let agent = agent.clone();
        let url = url.to_string();
        let done = Arc::clone(&done);
        let stop = Arc::clone(stop);
        let at = piece.at.clone();
        let (from, to) = (piece.from + piece.held, piece.to);
        running.push(std::thread::spawn(move || take(&agent, &url, &at, from, to, &done, &stop)));
    }
    let mut failed = None;
    while running.iter().any(|h| !h.is_finished()) {
        if stop.load(Ordering::Relaxed) {
            failed = Some(anyhow::anyhow!(crate::Stopped));
            break;
        }
        progress(Progress::Downloading { done: done.load(Ordering::Relaxed), total: whole });
        std::thread::sleep(std::time::Duration::from_millis(120));
    }
    for handle in running {
        match handle.join() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => failed = failed.or(Some(e)),
            Err(_) => failed = failed.or(Some(anyhow::anyhow!("a connection ended badly"))),
        }
    }
    if let Some(e) = failed {
        return Err(e);
    }
    progress(Progress::Downloading { done: whole, total: whole });
    join(path, &pieces, stop, progress)
}

/// Take one piece, from `from` up to but not including `to`, into `at`.
fn take(agent: &ureq::Agent, url: &str, at: &Path, from: u64, to: u64, done: &AtomicU64, stop: &AtomicBool) -> Result<()> {
    if from >= to {
        return Ok(());
    }
    let mut file = OpenOptions::new().create(true).append(true).open(at).with_context(|| format!("open {}", at.display()))?;
    let asked = agent.get(url).header("Range", format!("bytes={from}-{}", to - 1));
    let mut response = asked.call().context("start a piece of the download")?;
    match response.status().as_u16() {
        206 => {}
        status => bail!(crate::download::Refused(status)),
    }
    let mut body = response.body_mut().with_config().limit(u64::MAX).reader();
    let mut buf = vec![0u8; CHUNK];
    let mut at_byte = from;
    while at_byte < to {
        if stop.load(Ordering::Relaxed) {
            bail!(crate::Stopped);
        }
        let n = body.read(&mut buf).context("download a piece")?;
        if n == 0 {
            bail!("the server stopped sending a piece at {at_byte} of {to}");
        }
        let n = n.min((to - at_byte) as usize);
        file.write_all(&buf[..n]).with_context(|| format!("write {}", at.display()))?;
        at_byte += n as u64;
        done.fetch_add(n as u64, Ordering::Relaxed);
    }
    file.sync_all().with_context(|| format!("write {} through", at.display()))?;
    Ok(())
}

/// Join the pieces, in order, into the file's name. A piece shorter than it
/// should be is left where it is and the joining stops.
fn join(path: &Path, pieces: &[Piece], stop: &AtomicBool, progress: &mut dyn FnMut(Progress)) -> Result<()> {
    let part = whole_part(path);
    let total: u64 = pieces.iter().map(Piece::len).sum();
    let mut out = File::create(&part).with_context(|| format!("make {}", part.display()))?;
    let mut done = 0u64;
    for piece in pieces {
        let want = piece.len();
        let mut src = File::open(&piece.at).with_context(|| format!("open {}", piece.at.display()))?;
        let mut buf = vec![0u8; CHUNK];
        let mut copied = 0u64;
        while copied < want {
            if stop.load(Ordering::Relaxed) {
                bail!(crate::Stopped);
            }
            let n = src.read(&mut buf).context("read a piece")?;
            if n == 0 {
                bail!("{} holds {copied} of {want} bytes", piece.at.display());
            }
            let n = n.min((want - copied) as usize);
            out.write_all(&buf[..n]).with_context(|| format!("write {}", part.display()))?;
            copied += n as u64;
            done += n as u64;
            progress(Progress::Joining { done, total });
        }
    }
    out.sync_all().with_context(|| format!("write {} through", part.display()))?;
    drop(out);
    for piece in pieces {
        fs::remove_file(&piece.at).with_context(|| format!("delete {}", piece.at.display()))?;
    }
    fs::rename(&part, path).with_context(|| format!("name {} {}", part.display(), path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::sync::Mutex;

    /// What a server that keeps what it was asked answers with.
    struct Answers {
        data: Vec<u8>,
        /// Whether it says it will send from the middle.
        ranges: bool,
        asked: Mutex<Vec<String>>,
        stop: Arc<AtomicBool>,
    }

    /// A server on this computer that serves `data` at `/file` until it is
    /// told to stop, and keeps the first line of every request it had.
    fn serve(data: Vec<u8>, ranges: bool) -> (String, Arc<Answers>, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let answers = Arc::new(Answers { data, ranges, asked: Mutex::new(Vec::new()), stop: Arc::new(AtomicBool::new(false)) });
        let held = Arc::clone(&answers);
        let server = std::thread::spawn(move || {
            while !held.stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        answer(&held, stream);
                    }
                    Err(_) => std::thread::sleep(std::time::Duration::from_millis(5)),
                }
            }
        });
        (url, answers, server)
    }

    /// Answer one request, in the whole of it, then close.
    fn answer(server: &Answers, mut stream: std::net::TcpStream) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let mut range = None;
        loop {
            let mut header = String::new();
            if reader.read_line(&mut header).unwrap() == 0 || header == "\r\n" {
                break;
            }
            let lower = header.to_lowercase();
            if let Some(value) = lower.strip_prefix("range: bytes=") {
                let (from, to) = value.trim().split_once('-').unwrap_or(("0", ""));
                range = Some((from.parse::<u64>().unwrap_or(0), to.parse::<u64>().map(|t| t + 1).unwrap_or(server.data.len() as u64)));
            }
        }
        server.asked.lock().unwrap().push(line.trim_end().to_string() + &range.map(|(a, b)| format!(" bytes={a}-{b}")).unwrap_or_default());
        let head = line.starts_with("HEAD");
        let answer = match range {
            Some((from, to)) if server.ranges && !head => {
                let body = &server.data[from.min(server.data.len() as u64) as usize..to.min(server.data.len() as u64) as usize];
                format!(
                    "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                    from,
                    to.saturating_sub(1),
                    server.data.len(),
                    body.len()
                )
                .into_bytes()
                .into_iter()
                .chain(body.iter().copied())
                .collect::<Vec<u8>>()
            }
            _ => {
                let flags = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n",
                    server.data.len(),
                    if server.ranges { "Accept-Ranges: bytes\r\n" } else { "" }
                );
                let mut out = flags.into_bytes();
                if !head {
                    out.extend_from_slice(&server.data);
                }
                out
            }
        };
        let _ = stream.write_all(&answer);
    }

    /// A file whose bytes name their own place, so a piece put in the wrong
    /// place shows.
    fn pattern(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i % 251) as u8).collect()
    }

    fn place(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("skyward-segments-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_part_is_named_after_its_file_and_its_number() {
        assert_eq!(piece(Path::new("/sdcard/downloaded_rom/a.zip"), 2), Path::new("/sdcard/downloaded_rom/a.zip.piece2.part"));
    }

    #[test]
    fn a_file_is_taken_in_pieces_and_put_back_together() {
        let data = pattern(6 << 20);
        let (url, server, held) = serve(data.clone(), true);
        let dir = place("together");
        let path = dir.join("a.zip");
        let mut seen = Vec::new();
        fetch(&crate::http::agent(Default::default()), &url, &path, 4, &Arc::new(AtomicBool::new(false)), &mut |p| seen.push(p)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), data, "the pieces in the file's own order");
        assert!(!dir.join("a.zip.part").exists(), "nothing left half made");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1, "the pieces are gone");
        let asked = server.asked.lock().unwrap().clone();
        assert_eq!(asked.iter().filter(|r| r.starts_with("GET")).count(), 4, "one connection for each piece: {asked:?}");
        assert!(asked.iter().any(|r| r.contains("bytes=0-")), "the first piece: {asked:?}");
        assert!(seen.iter().any(|p| matches!(p, Progress::Joining { .. })), "the joining is told of");
        assert_eq!(seen.last(), Some(&Progress::Joining { done: 6 << 20, total: 6 << 20 }));
        server.stop.store(true, Ordering::Relaxed);
        held.join().unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn what_a_dropped_connection_left_is_asked_for_from_where_it_stopped() {
        let data = pattern(6 << 20);
        let (url, server, held) = serve(data.clone(), true);
        let dir = place("resume");
        let path = dir.join("a.zip");
        let base = data.len() as u64 / 4;
        fs::write(piece(&path, 1), &data[base as usize..(base + 1000) as usize]).unwrap();
        fetch(&crate::http::agent(Default::default()), &url, &path, 4, &Arc::new(AtomicBool::new(false)), &mut |_| {}).unwrap();
        assert_eq!(fs::read(&path).unwrap(), data);
        let asked = server.asked.lock().unwrap().clone();
        assert!(asked.iter().any(|r| r.contains(&format!("bytes={}-", base + 1000))), "the second piece from where it stopped: {asked:?}");
        assert!(!asked.iter().any(|r| r.contains(&format!("bytes={base}-"))), "what was held is not asked for again: {asked:?}");
        assert_eq!(asked.iter().filter(|r| r.starts_with("GET")).count(), 4, "one connection for each piece that still has bytes to come: {asked:?}");
        server.stop.store(true, Ordering::Relaxed);
        held.join().unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_server_that_will_not_send_from_the_middle_sends_it_all_at_once() {
        let data = pattern(6 << 20);
        let (url, server, held) = serve(data.clone(), false);
        let dir = place("wholesale");
        let path = dir.join("a.zip");
        fetch(&crate::http::agent(Default::default()), &url, &path, 4, &Arc::new(AtomicBool::new(false)), &mut |_| {}).unwrap();
        assert_eq!(fs::read(&path).unwrap(), data);
        let asked = server.asked.lock().unwrap().clone();
        assert_eq!(asked.iter().filter(|r| r.starts_with("GET")).count(), 1, "one connection for the whole file: {asked:?}");
        server.stop.store(true, Ordering::Relaxed);
        held.join().unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_small_file_is_not_cut_up() {
        let data = pattern(256 << 10);
        let (url, server, held) = serve(data.clone(), true);
        let dir = place("small");
        let path = dir.join("a.zip");
        fetch(&crate::http::agent(Default::default()), &url, &path, 8, &Arc::new(AtomicBool::new(false)), &mut |_| {}).unwrap();
        assert_eq!(fs::read(&path).unwrap(), data);
        let asked = server.asked.lock().unwrap().clone();
        assert_eq!(asked.iter().filter(|r| r.starts_with("GET")).count(), 1, "one connection though eight were asked for: {asked:?}");
        server.stop.store(true, Ordering::Relaxed);
        held.join().unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_stop_leaves_the_pieces_to_carry_on_from() {
        let data = pattern(6 << 20);
        let (url, server, held) = serve(data.clone(), true);
        let dir = place("stopped");
        let path = dir.join("a.zip");
        let stop = Arc::new(AtomicBool::new(true));
        let why = fetch(&crate::http::agent(Default::default()), &url, &path, 4, &stop, &mut |_| {}).unwrap_err();
        assert!(why.is::<crate::Stopped>(), "{why:#}");
        assert!(!path.exists(), "nothing whole");
        server.stop.store(true, Ordering::Relaxed);
        held.join().unwrap();
        fs::remove_dir_all(&dir).unwrap();
    }
}
