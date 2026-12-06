//! A page read the way a browser reads one without a browser engine: the
//! words it shows, in the order it shows them, and the addresses of the
//! links in it.

use anyhow::{bail, Context, Result};
use std::io::Read;

/// The most of a page that is read, and the most links kept of it.
const MAX_BYTES: u64 = 4 * 1024 * 1024;
const MAX_LINKS: usize = 300;

/// A link in a page: the words it shows, and where it goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub name: String,
    pub url: String,
}

/// A page as the browser pages show it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    /// The address it was read from, once a relative one is made whole.
    pub url: String,
    pub title: String,
    /// The lines of it, in reading order, with the markup gone.
    pub text: Vec<String>,
    pub links: Vec<Link>,
}

/// Read the page at `url`.
pub fn open(agent: &ureq::Agent, url: &str, ua: &str) -> Result<Page> {
    let url = address(url).context("no address to open")?;
    let mut request = agent.get(&url);
    // The identity the browser is set to, or none at all when it is told
    // to send none.
    if !ua.is_empty() {
        request = request.header("User-Agent", ua);
    }
    let mut response = request.call().context("ask for the page")?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        bail!("the server answered {status}");
    }
    let mut html = String::new();
    response
        .body_mut()
        .with_config()
        .limit(MAX_BYTES)
        .reader()
        .read_to_string(&mut html)
        .context("read the page")?;
    Ok(parse(&url, &html))
}

/// `url` made whole: a bare name is read as `http://`, and a page read over
/// https keeps its scheme unless another is given.
pub fn address(url: &str) -> Option<String> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    match url.contains("://") {
        true => Some(url.to_string()),
        false => Some(format!("http://{url}")),
    }
}

/// Where `href` goes from the page at `base`.
pub fn resolve(base: &str, href: &str) -> Option<String> {
    let href = href.trim();
    if href.is_empty() || href.starts_with('#') || href.starts_with("javascript:") {
        return None;
    }
    if href.contains("://") {
        return Some(href.to_string());
    }
    let (scheme, rest) = base.split_once("://")?;
    let host_end = rest.find('/').unwrap_or(rest.len());
    let (host, _) = rest.split_at(host_end);
    if let Some(path) = href.strip_prefix("//") {
        return Some(format!("{scheme}://{path}"));
    }
    if href.starts_with('/') {
        return Some(format!("{scheme}://{host}{href}"));
    }
    Some(format!("{scheme}://{host}/{href}"))
}

/// The page `html` read from `url`.
pub fn parse(url: &str, html: &str) -> Page {
    let mut text = Vec::new();
    let mut links = Vec::new();
    let mut title = String::new();
    let mut line = String::new();
    let mut link: Option<(String, String)> = None;
    let mut in_title = false;
    // Elements whose content is not shown are skipped whole.
    let mut skipping: Option<String> = None;
    let mut chars = html.char_indices().peekable();
    while let Some((i, ch)) = chars.next() {
        if ch == '<' {
            let mut tag = String::new();
            for (_, c) in chars.by_ref() {
                if c == '>' {
                    break;
                }
                tag.push(c);
            }
            let tag = tag.trim().to_string();
            let name: String = tag
                .trim_start_matches('/')
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            let closing = tag.starts_with('/');
            if let Some(open) = &skipping {
                if closing && &name == open {
                    skipping = None;
                }
                continue;
            }
            match name.as_str() {
                "script" | "style" | "head" | "noscript" if !closing => {
                    // `head` is skipped but the title inside it is kept.
                    if name == "head" {
                        if let Some(start) = html[i..].to_ascii_lowercase().find("<title") {
                            let from = i + start;
                            if let Some(end) = html[from..].find("</title>") {
                                let inner = &html[from..from + end];
                                let inner = inner.split_once('>').map(|(_, t)| t).unwrap_or("");
                                title = words(&decode(inner));
                            }
                        }
                    }
                    skipping = Some(name.clone());
                }
                "title" if !closing => in_title = true,
                "title" => in_title = false,
                "a" if !closing => {
                    let href = attr(&tag, "href").unwrap_or_default();
                    link = resolve(url, &href).map(|to| (String::new(), to));
                }
                "a" => {
                    if let Some((name, to)) = link.take() {
                        let name = if name.trim().is_empty() { to.clone() } else { name.trim().to_string() };
                        if links.len() < MAX_LINKS && !links.iter().any(|l: &Link| l.url == to) {
                            links.push(Link { name, url: to });
                        }
                    }
                }
                "br" | "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "section" | "article" | "header" | "footer" | "blockquote" | "pre" | "table" => {
                    flush(&mut line, &mut text);
                }
                _ => {}
            }
            continue;
        }
        if skipping.is_some() {
            continue;
        }
        if in_title {
            title.push(ch);
            continue;
        }
        let ch = match ch {
            '&' => {
                let mut entity = String::new();
                for (_, c) in chars.by_ref() {
                    if c == ';' || entity.len() > 10 {
                        break;
                    }
                    entity.push(c);
                }
                entity_char(&entity).unwrap_or(' ')
            }
            c if c.is_whitespace() => ' ',
            c => c,
        };
        line.push(ch);
        if let Some((name, _)) = &mut link {
            name.push(ch);
        }
    }
    flush(&mut line, &mut text);
    let title = words(&title);
    Page { url: url.to_string(), title, text, links }
}

/// A line ended where the markup says one is.
fn flush(line: &mut String, text: &mut Vec<String>) {
    let seen = words(line);
    line.clear();
    if !seen.is_empty() {
        text.push(seen);
    }
}

/// `text` with its runs of spaces made one, and its ends trimmed.
fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The value of `name` in `tag`, if it has one.
fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(name) {
        let at = from + at;
        let after = &tag[at + name.len()..];
        let after = after.trim_start();
        if let Some(rest) = after.strip_prefix('=') {
            let rest = rest.trim_start();
            let quoted = rest.strip_prefix('"').or_else(|| rest.strip_prefix('\''));
            return Some(match quoted {
                Some(q) => q.split(|c| c == '"' || c == '\'').next().unwrap_or_default().to_string(),
                None => rest.split(|c: char| c.is_whitespace() || c == '>').next().unwrap_or_default().to_string(),
            });
        }
        from = at + name.len();
    }
    None
}

/// `text` with the entities in it put back as the characters they stand for.
fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let tail = &rest[at + 1..];
        match tail.find(';').filter(|end| *end <= 10) {
            Some(end) => {
                out.push(entity_char(&tail[..end]).unwrap_or(' '));
                rest = &tail[end + 1..];
            }
            None => {
                out.push('&');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// What the entity named `name` stands for, if it is one the pages use.
fn entity_char(name: &str) -> Option<char> {
    match name.trim_end_matches(';') {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" | "#39" => Some('\''),
        "nbsp" | "ensp" | "emsp" => Some(' '),
        "hellip" => Some('…'),
        "mdash" => Some('—'),
        "ndash" => Some('–'),
        "middot" => Some('·'),
        other => {
            let digits = other.strip_prefix('#')?;
            let code = match digits.strip_prefix('x').or_else(|| digits.strip_prefix('X')) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => digits.parse().ok()?,
            };
            char::from_u32(code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_read_as_its_lines_and_links() {
        let html = "<html><head><title>Skyward &amp; miro</title></head><body><h1>Recovery</h1><p>Welcome to <a href=\"/docs\">the docs</a>.</p><a href=\"https://example.com/x\">Elsewhere</a><script>var a = '<p>no</p>';</script></body></html>";
        let page = parse("http://10.0.0.2/", html);
        assert_eq!(page.title, "Skyward & miro");
        assert_eq!(page.text, ["Recovery", "Welcome to the docs.", "Elsewhere"]);
        assert_eq!(page.links.len(), 2);
        assert_eq!(page.links[0].url, "http://10.0.0.2/docs");
        assert_eq!(page.links[0].name, "the docs");
        assert_eq!(page.links[1].url, "https://example.com/x");
    }

    #[test]
    fn a_bare_name_is_read_over_http() {
        assert_eq!(address("example.com").as_deref(), Some("http://example.com"));
        assert_eq!(address(" https://example.com/x ").as_deref(), Some("https://example.com/x"));
        assert_eq!(address("  "), None);
        assert_eq!(resolve("https://a.io/x/y", "z").as_deref(), Some("https://a.io/z"));
        assert_eq!(resolve("https://a.io/x/y", "#top"), None);
    }
}
