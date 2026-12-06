//! Pages read over the network: the address in the bar, the page that
//! answered, and the pages shown before.

use super::*;
use crate::app::own;
use skyward_net::browse::{address, Link, Page};

/// One page open, with the addresses walked inside it: what the bar shows
/// while the tab is the one in front, what came back there, and the way
/// back through it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub url: String,
    pub page: Option<Result<Page, String>>,
    /// The addresses walked in this tab, oldest first, the one shown last.
    pub hist: Vec<String>,
}

impl Tab {
    pub fn empty() -> Tab {
        Tab { url: String::new(), page: None, hist: Vec::new() }
    }

    /// What the tab is called where tabs are listed: its page's title, else
    /// its address, else nothing at all.
    pub fn title(&self) -> Option<&str> {
        match &self.page {
            Some(Ok(page)) if !page.title.trim().is_empty() => Some(page.title.trim()),
            _ if !self.url.trim().is_empty() => Some(self.url.trim()),
            _ => None,
        }
    }
}

/// How many tabs may be open at once.
pub const TABS_MOST: usize = 12;
/// How many closed tabs may be opened again.
pub const TABS_CLOSED: usize = 6;
/// How far back one tab remembers the way it came.
pub const TABS_HIST: usize = 60;

/// What the browser pages share: where the bar points, what came back, and
/// what was shown before.
#[derive(Clone, Debug, PartialEq)]
pub struct Browser {
    /// The address the bar shows.
    pub url: String,
    /// The page read at that address, or why it could not be.
    pub page: Option<Result<Page, String>>,
    /// Whether a page is being read now.
    pub opening: bool,
    /// The addresses a page was read at, oldest first.
    pub history: Vec<String>,
    /// The addresses kept to open again, the last one first.
    pub bookmarks: Vec<String>,
    /// The tabs open, in the order they were opened. The one at `at` is what
    /// the bar and the pages show.
    pub tabs: Vec<Tab>,
    /// Which of them is in front.
    pub at: usize,
    /// The tabs closed last, the newest first, kept to be opened again.
    pub closed: Vec<Tab>,
}

/// The name a saved page is kept under: its title, cut of what a name may
/// not hold and of its length, and its host where the title says nothing.
pub fn save_name(title: &str, url: &str) -> String {
    let cleaned: String = title
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'))
        .take(60)
        .collect();
    let cleaned = cleaned.trim();
    let stem = match cleaned.is_empty() {
        true => url.split("://").nth(1).unwrap_or(url).split(['/', '?', '#']).next().unwrap_or("page").to_string(),
        false => cleaned.to_string(),
    };
    format!("{stem}.html")
}

pub const BROWSE_SAVE_NONE: Text = own("还没读到页面，没东西可存", "還沒讀到頁面，沒東西可存", "No page read yet, so nothing to save");
pub const BROWSE_SAVE_STARTED: Text = own("已放进下载，存成 ", "已放進下載，存成 ", "Handed to the downloads as ");

/// A search engine the browser can look words up in: its name in the three
/// tongues, and the address a query is put behind.
pub struct Engine {
    pub name: Text,
    pub query: &'static str,
}

/// The engines offered, the first one taken until another is chosen.
pub const ENGINES: [Engine; 4] = [
    Engine { name: own("必应", "Bing", "Bing"), query: "https://www.bing.com/search?q=" },
    Engine { name: own("百度", "Baidu", "Baidu"), query: "https://www.baidu.com/s?wd=" },
    Engine { name: own("谷歌", "Google", "Google"), query: "https://www.google.com/search?q=" },
    Engine { name: own("DuckDuckGo", "DuckDuckGo", "DuckDuckGo"), query: "https://duckduckgo.com/?q=" },
];

/// What a site is told this browser is.
pub struct Identity {
    /// The name the page shows it by.
    pub name: Text,
    /// The identity itself, sent as `User-Agent`; none is sent when it is
    /// empty.
    pub ua: &'static str,
}

/// The identities the browser can wear, the first one being its own.
pub const IDENTITIES: [Identity; 5] = [
    Identity {
        name: own("Skyward", "Skyward", "Skyward"),
        ua: "Mozilla/5.0 (Linux; Android 14; Skyward) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36",
    },
    Identity {
        name: own("安卓手机", "安卓手機", "Android phone"),
        ua: "Mozilla/5.0 (Linux; Android 14; Pixel 7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36",
    },
    Identity {
        name: own("桌面 Chrome", "桌面 Chrome", "Desktop Chrome"),
        ua: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36",
    },
    Identity {
        name: own("iPad", "iPad", "iPad"),
        ua: "Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1",
    },
    Identity {
        name: own("不发送", "不送出", "None"),
        ua: "",
    },
];

/// The identity at `which`, for the page that lists them and the address
/// bar that names it.
pub fn identity(which: usize) -> &'static Identity {
    &IDENTITIES[which.min(IDENTITIES.len() - 1)]
}

/// What a site is treated as, by the host its address names: the identity
/// its pages are asked for under, whether they are read with nothing around
/// them, and whether they are kept out of the history.
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    pub host: String,
    /// The identity to ask it for pages under, or none to wear the one the
    /// browser has on.
    pub identity: Option<usize>,
    pub reader: bool,
    pub private: bool,
}

impl Site {
    pub fn new(host: &str) -> Site {
        Site { host: host.to_string(), identity: None, reader: false, private: false }
    }

    /// Whether it is treated in any way of its own, rather than as any
    /// other site is.
    pub fn of_its_own(&self) -> bool {
        self.identity.is_some() || self.reader || self.private
    }
}

/// The hosts whose links are ads or counting, written into the build: there
/// is no list to fetch, and a recovery reads a page now and then rather than
/// every day. A link on one of them, or on a name under one, is taken out of
/// the page before it is shown.
pub const AD_HOSTS: [&str; 32] = [
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adservice.google.com",
    "google-analytics.com",
    "googletagmanager.com",
    "googletagservices.com",
    "adnxs.com",
    "adsrvr.org",
    "rubiconproject.com",
    "pubmatic.com",
    "openx.net",
    "criteo.com",
    "criteo.net",
    "taboola.com",
    "outbrain.com",
    "casalemedia.com",
    "smartadserver.com",
    "adcolony.com",
    "applovin.com",
    "unityads.unity3d.com",
    "inmobi.com",
    "chartboost.com",
    "vungle.com",
    "ironsrc.com",
    "gdt.qq.com",
    "tanx.com",
    "pos.baidu.com",
    "hm.baidu.com",
    "cnzz.com",
    "umeng.com",
    "talkingdata.com",
];

/// Whether `url` points at one of those hosts.
pub fn ad_link(url: &str) -> bool {
    let host = host_of(url);
    host.split('.').count() > 0
        && AD_HOSTS.iter().any(|ad| host == *ad || host.ends_with(&format!(".{ad}")))
}

/// The host `url` names, as a site is known by: no scheme, port or path,
/// and in lower case.
pub fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    let host = host.split(':').next().unwrap_or(host);
    host.trim().trim_end_matches('.').to_ascii_lowercase()
}

/// The names a link ends with where it points at a file this machine can
/// take and keep: archives, images, packages.
const SNIFFABLE: [&str; 13] = ["zip", "7z", "rar", "tar", "gz", "xz", "zst", "img", "iso", "bin", "apk", "jar", "tgz"];

/// The name `words` gives a file, where they read as one: a dot and no
/// room between the parts, and nothing a name may not hold.
pub fn named_file(words: &str) -> Option<String> {
    let words = words.trim();
    if words.is_empty() || words.chars().any(|c| c.is_whitespace() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')) {
        return None;
    }
    let (stem, tail) = words.rsplit_once('.')?;
    if stem.is_empty() || tail.is_empty() || !sniffable(words) {
        return None;
    }
    Some(words.chars().take(96).collect())
}

/// Whether `name` is a page the browser saved: the HTML it writes ends so.
pub fn saved_page(name: &str) -> bool {
    let tail = name.rsplit('.').next().unwrap_or("");
    name.contains('.') && (tail.eq_ignore_ascii_case("html") || tail.eq_ignore_ascii_case("htm"))
}

/// Whether `url` names such a file, read by its last dot past the query.
pub fn sniffable(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let last = path.rsplit('/').next().unwrap_or("");
    match last.rsplit_once('.') {
        Some((_, tail)) => SNIFFABLE.iter().any(|kind| tail.eq_ignore_ascii_case(kind)),
        None => false,
    }
}

/// Whether what was typed is an address rather than words to look up: it
/// names a scheme, or holds a dot and no room between its parts.
pub fn is_address(typed: &str) -> bool {
    let typed = typed.trim();
    if typed.is_empty() || typed.chars().any(char::is_whitespace) {
        return false;
    }
    typed.contains("://") || (typed.contains('.') && !typed.starts_with('.') && !typed.ends_with('.'))
}

/// Where `words` are looked up in the engine at `which`.
pub fn search_url(which: usize, words: &str) -> String {
    let engine = &ENGINES[which.min(ENGINES.len() - 1)];
    format!("{}{}", engine.query, escape(words.trim()))
}

/// Words as an address holds them: everything but the letters and digits
/// that need no escape given as `%` and its byte in hex.
fn escape(words: &str) -> String {
    let mut out = String::new();
    for byte in words.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*byte as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

impl Browser {
    pub fn new() -> Browser {
        Browser {
            url: String::new(),
            page: None,
            opening: false,
            history: Vec::new(),
            bookmarks: Vec::new(),
            tabs: vec![Tab::empty()],
            at: 0,
            closed: Vec::new(),
        }
    }

    /// The tab in front.
    pub fn at_tab(&self) -> &Tab {
        self.tabs.get(self.at).unwrap_or(&self.tabs[0])
    }

    /// Whether the tab in front has an address to go back to.
    pub fn can_go_back(&self) -> bool {
        self.at_tab().hist.len() >= 2
    }

    /// Write the bar's address and page back into the tab they belong to,
    /// before another tab is brought in front.
    fn keep(&mut self) {
        if let Some(tab) = self.tabs.get_mut(self.at) {
            tab.url = self.url.clone();
            tab.page = self.page.clone();
        }
    }

    /// Bring the tab at `at` back into the bar and the pages.
    fn wake(&mut self) {
        let tab = self.tabs.get(self.at).cloned().unwrap_or_else(Tab::empty);
        self.url = tab.url;
        self.page = tab.page;
    }

    /// Keep the address the bar shows, once: whether it was kept now.
    /// The link at `k` of the page read, if the page holds that many.
    /// The links on the page that name a file rather than a page: what the
    /// sniff page offers to the downloads.
    pub fn sniffed(&self) -> Vec<&Link> {
        self.here()
            .map(|page| page.links.iter().filter(|link| sniffable(&link.url)).collect())
            .unwrap_or_default()
    }

    pub fn link(&self, k: usize) -> Option<&Link> {
        self.here().and_then(|page| page.links.get(k))
    }

    pub fn bookmark(&mut self) -> bool {
        let url = self.url.trim().to_string();
        if url.is_empty() || self.bookmarks.iter().any(|kept| *kept == url) {
            return false;
        }
        self.bookmarks.insert(0, url);
        true
    }

    /// The page shown, once one is read.
    pub fn here(&self) -> Option<&Page> {
        self.page.as_ref()?.as_ref().ok()
    }

    /// Why no page shows, when one was asked for and did not come.
    pub fn failed(&self) -> Option<&str> {
        match &self.page {
            Some(Err(why)) => Some(why),
            _ => None,
        }
    }
}

impl Default for Browser {
    fn default() -> Browser {
        Browser::new()
    }
}

impl App {
    /// Open the address the bar shows, made whole: the runtime reads it.
    /// Save the page read as it came: its source taken whole into the
    /// downloads, under a name made from its title.
    pub(super) fn browse_save(&mut self, now: u64) -> Vec<Effect> {
        let l = self.state.lang;
        let url = self.state.browser.url.trim().to_string();
        let Some(page) = self.state.browser.here() else {
            self.say(l.pick(BROWSE_SAVE_NONE), now);
            return Vec::new();
        };
        let name = save_name(&page.title, &url);
        let said = format!("{}{}", l.pick(BROWSE_SAVE_STARTED), name);
        self.say(&said, now);
        self.dl_push(url, name)
    }

    pub(super) fn browse_typed(&mut self) -> Vec<Effect> {
        let typed = self.state.browser.url.trim().to_string();
        // An address is read as one; anything else is words to look up in
        // the engine that is chosen.
        let Some(url) = (match is_address(&typed) {
            true => address(&typed),
            false => Some(search_url(self.state.engine, &typed)),
        }) else {
            return Vec::new();
        };
        self.browse_to(url)
    }

    /// Open `url` in the browser pages.
    pub(super) fn browse_to(&mut self, url: String) -> Vec<Effect> {
        let Some(whole) = address(&url) else { return Vec::new() };
        let browser = &mut self.state.browser;
        browser.url = whole.clone();
        browser.opening = true;
        browser.keep();
        self.refresh();
        let ua = self.identity_for(&whole).ua.to_string();
        vec![Effect::Browse { url: whole, ua }]
    }

    /// The page the runtime read at `url`, or why it could not be.
    pub fn browsed(&mut self, url: String, page: Result<Page, String>) {
        // What the blocker takes out is taken out before the page is shown,
        // so its links are neither touched nor sniffed, and the page's own
        // text reads as it did.
        let host = host_of(&url);
        let mut page = page;
        let mut taken = 0;
        if self.state.adblock && !self.state.ads_ok.iter().any(|kept| kept == &host) {
            if let Ok(read) = &mut page {
                let before = read.links.len();
                read.links.retain(|link| !ad_link(&link.url));
                taken = before - read.links.len();
            }
        }
        self.state.blocked += taken as u64;
        self.state.blocked_here = taken;
        let site = self.site(&host);
        let private = self.state.private || site.is_some_and(|site| site.private);
        // A page read from a file has nothing around it to show, so it is
        // read in the reader whatever the site says.
        let reader = site.is_some_and(|site| site.reader) || url.starts_with("file://");
        let browser = &mut self.state.browser;
        if !private && !browser.history.iter().any(|h| h == &url) {
            browser.history.push(url.clone());
        }
        // A page that answered for a tab left behind is put back in that
        // tab, rather than in front of the one that took its place.
        let at = match browser.tabs.iter().position(|tab| tab.url == url && tab.page.is_none()) {
            Some(k) => k,
            None => browser.at,
        };
        let behind = at != browser.at;
        if let Some(tab) = browser.tabs.get_mut(at) {
            tab.url = url.clone();
            tab.page = Some(page);
            if tab.hist.last() != Some(&url) {
                tab.hist.push(url.clone());
                let over = tab.hist.len().saturating_sub(TABS_HIST);
                if over > 0 {
                    tab.hist.drain(..over);
                }
            }
        }
        if !behind {
            // The tab in front shows what came back for it.
            let tab = browser.tabs[at].clone();
            browser.url = tab.url;
            browser.page = tab.page;
            browser.opening = false;
        }
        self.refresh();
        if reader && self.screen() != Screen::BrowserReader {
            self.open(Screen::BrowserReader);
        }
    }
}

impl App {
    /// A tab of its own, empty, brought to the front at once.
    pub(super) fn tab_new(&mut self, now: u64) {
        if self.state.browser.tabs.len() >= TABS_MOST {
            self.say(self.state.lang.pick(BROWSE_TAB_FULL), now);
            return;
        }
        let here = self.state.browser.at_tab();
        if here.url.trim().is_empty() && here.page.is_none() {
            return;
        }
        let browser = &mut self.state.browser;
        browser.keep();
        browser.tabs.insert(browser.at + 1, Tab::empty());
        browser.at += 1;
        browser.url.clear();
        browser.page = None;
        browser.opening = false;
        self.refresh();
    }

    /// Bring the tab at `k` to the front.
    pub(super) fn tab_open(&mut self, k: usize) {
        if k >= self.state.browser.tabs.len() || k == self.state.browser.at {
            return;
        }
        let browser = &mut self.state.browser;
        browser.keep();
        browser.at = k;
        browser.wake();
        browser.opening = false;
        self.refresh();
    }

    /// Close the tab at `k`, the one in front moving to its neighbour. The
    /// last tab is emptied rather than closed: one is always open.
    pub(super) fn tab_close(&mut self, k: usize) {
        if k >= self.state.browser.tabs.len() {
            return;
        }
        let browser = &mut self.state.browser;
        if browser.tabs.len() <= 1 {
            browser.tabs[0] = Tab::empty();
            browser.at = 0;
            browser.url.clear();
            browser.page = None;
            browser.opening = false;
            self.refresh();
            return;
        }
        browser.keep();
        let gone = browser.tabs.remove(k);
        if gone.url.trim().is_empty() && gone.page.is_none() {
            // An empty tab leaves nothing to open again.
        } else {
            browser.closed.insert(0, gone);
            browser.closed.truncate(TABS_CLOSED);
        }
        if k < browser.at {
            browser.at -= 1;
        } else if browser.at >= browser.tabs.len() {
            browser.at = browser.tabs.len() - 1;
        }
        browser.wake();
        browser.opening = false;
        self.refresh();
    }

    /// Open the tab closed last again, beside the one in front.
    pub(super) fn tab_undo(&mut self, now: u64) {
        if self.state.browser.closed.is_empty() {
            return;
        }
        if self.state.browser.tabs.len() >= TABS_MOST {
            self.say(self.state.lang.pick(BROWSE_TAB_FULL), now);
            return;
        }
        let browser = &mut self.state.browser;
        let tab = browser.closed.remove(0);
        browser.keep();
        browser.tabs.insert(browser.at + 1, tab);
        browser.at += 1;
        browser.wake();
        browser.opening = false;
        self.refresh();
    }

    /// Walk the tab in front one address back, where it came from.
    pub(super) fn browse_back(&mut self) -> Vec<Effect> {
        let at = self.state.browser.at;
        let Some(tab) = self.state.browser.tabs.get_mut(at) else { return Vec::new() };
        if tab.hist.len() < 2 {
            return Vec::new();
        }
        tab.hist.pop();
        let Some(prev) = tab.hist.last().cloned() else { return Vec::new() };
        self.browse_to(prev)
    }

    /// 隐身 on and off again: with it on, the pages read are not kept.
    pub(super) fn browse_private(&mut self, now: u64) {
        self.state.private = !self.state.private;
        let said = match self.state.private {
            true => BROWSE_PRIVATE_ON,
            false => BROWSE_PRIVATE_OFF,
        };
        self.say(self.state.lang.pick(said), now);
        self.refresh();
    }

    /// Turn the blocker on or off, as the page's switch says.
    pub(super) fn ads_toggle(&mut self) {
        self.state.adblock = !self.state.adblock;
        self.refresh();
    }

    /// Let the site the address bar names through the blocker, or hold it to
    /// it again.
    pub(super) fn ads_site(&mut self, now: u64) {
        let host = host_of(&self.state.browser.url);
        if host.is_empty() {
            self.say(self.state.lang.pick(BROWSE_ADS_NEED_SITE), now);
            return;
        }
        match self.state.ads_ok.iter().position(|kept| kept == &host) {
            Some(at) => {
                self.state.ads_ok.remove(at);
            }
            None => self.state.ads_ok.push(host),
        }
        self.refresh();
    }

    /// Put the count back to none.
    pub(super) fn ads_clear(&mut self, now: u64) {
        self.state.blocked = 0;
        self.state.blocked_here = 0;
        self.say(self.state.lang.pick(BROWSE_ADS_CLEARED), now);
        self.refresh();
    }

    /// The site `host` is treated as, if it is kept.
    pub fn site(&self, host: &str) -> Option<&Site> {
        self.state.sites.iter().find(|site| site.host == host)
    }

    /// The identity a page at `url` is asked for under: its site's where one
    /// is kept for it, and the browser's own where not.
    pub fn identity_for(&self, url: &str) -> &'static Identity {
        match self.site(&host_of(url)).and_then(|site| site.identity) {
            Some(k) => identity(k),
            None => identity(self.state.identity),
        }
    }

    /// Keep the site the address bar names, and open its page; the site is
    /// kept as any other is until it is said otherwise.
    pub(super) fn site_add(&mut self, now: u64) -> Vec<Effect> {
        let host = host_of(&self.state.browser.url);
        if host.is_empty() {
            self.say(self.state.lang.pick(BROWSE_SITE_NEED_ADDRESS), now);
            return Vec::new();
        }
        if self.site(&host).is_none() {
            self.state.sites.push(Site::new(&host));
        }
        let at = self.state.sites.iter().position(|site| site.host == host).unwrap_or(0);
        self.refresh();
        self.act(Action::Open(Screen::BrowserSite(at)), now)
    }

    /// Wear the next identity for the site at `k`, going back to the
    /// browser's own after the last.
    pub(super) fn site_identity(&mut self, k: usize) {
        if let Some(site) = self.state.sites.get_mut(k) {
            site.identity = match site.identity {
                None => Some(0),
                Some(worn) if worn + 1 < IDENTITIES.len() => Some(worn + 1),
                Some(_) => None,
            };
            self.refresh();
        }
    }

    /// Read the site at `k` in the reader, or not.
    pub(super) fn site_reader(&mut self, k: usize) {
        if let Some(site) = self.state.sites.get_mut(k) {
            site.reader = !site.reader;
            self.refresh();
        }
    }

    /// Keep the site at `k` out of the history, or let it in again.
    pub(super) fn site_private(&mut self, k: usize) {
        if let Some(site) = self.state.sites.get_mut(k) {
            site.private = !site.private;
            self.refresh();
        }
    }

    /// Treat the site at `k` as any other again, and put its page away.
    pub(super) fn site_forget(&mut self, k: usize, now: u64) -> Vec<Effect> {
        if k < self.state.sites.len() {
            self.state.sites.remove(k);
            self.say(self.state.lang.pick(BROWSE_SITE_GONE), now);
        }
        self.back(now)
    }

    /// The runtime listed `folder` of the downloads for the offline page, or
    /// could not read it: the pages saved there, newest first.
    pub fn set_offline(&mut self, folder: String, files: Result<Vec<FileRow>, String>) {
        self.state.offline_folder = folder;
        match files {
            Ok(rows) => {
                let mut pages: Vec<FileRow> =
                    rows.into_iter().filter(|row| row.kind == FileKind::File && saved_page(&row.name)).collect();
                pages.sort_by(|a, b| b.modified.cmp(&a.modified));
                self.state.offline = pages;
                self.state.offline_why = None;
            }
            Err(why) => {
                self.state.offline.clear();
                self.state.offline_why = Some(why);
            }
        }
        self.refresh();
    }

    /// Hand the page saved at `k` in the list to the runtime to read.
    pub(super) fn browse_offline(&mut self, k: usize) -> Vec<Effect> {
        let folder = self.state.offline_folder.clone();
        let Some(row) = self.state.offline.get(k) else { return Vec::new() };
        let path = format!("{}/{}", folder.trim_end_matches('/'), row.name);
        vec![Effect::OpenOffline(path)]
    }

    /// Hand the `k`th file the page names to the downloads, as the save cell
    /// hands the page itself.
    pub(super) fn browse_sniff_get(&mut self, k: usize, now: u64) -> Vec<Effect> {
        let Some(link) = self.state.browser.sniffed().get(k).map(|link| (*link).clone()) else {
            return Vec::new();
        };
        // The link's own words name the file where they look like one, the
        // address does when they do not.
        let name = match named_file(&link.name) {
            Some(name) => name,
            None => name_of(&link.url),
        };
        let said = format!("{}{}", self.state.lang.pick(BROWSE_SNIFF_STARTED), name);
        self.say(&said, now);
        self.dl_push(link.url, name)
    }

    /// Clear what the clear-data page has ticked, and say how many of the
    /// four went.
    pub(super) fn browse_clear(&mut self, now: u64) -> Vec<Effect> {
        let mut fx = Vec::new();
        let mut went = 0;
        for (k, on) in self.state.clear.iter().copied().enumerate() {
            if !on {
                continue;
            }
            match k {
                0 => self.state.browser.history.clear(),
                1 => self.state.browser.bookmarks.clear(),
                2 => self.state.dl.tasks.clear(),
                _ => {
                    self.state.clipboard.clear();
                    fx.push(Effect::ClipWrite(String::new()));
                }
            }
            went += 1;
        }
        self.refresh();
        if went == 0 {
            self.say(self.state.lang.pick(BROWSE_CLEAR_NONE), now);
            return fx;
        }
        self.back(now);
        self.say(self.state.lang.pick(BROWSE_CLEARED), now);
        fx
    }
}

pub const BROWSE_ADDRESS: Text = own("地址", "位址", "Address");
pub const BROWSE_OPEN: Text = own("打开", "開啟", "Open");
pub const BROWSE_LOADING: Text = own("正在读取这一页…", "正在讀取這一頁…", "Reading the page…");
pub const BROWSE_HINT: Text = own("输入地址后点打开；只读文字和链接，不跑网页里的脚本。", "輸入位址後點開啟；只讀文字和連結，不跑網頁裡的腳本。", "Type an address and open it: the words and links are read, the scripts are not run.");
pub const BROWSE_EMPTY: Text = own("这一页没有可读的文字。", "這一頁沒有可讀的文字。", "The page holds no words to read.");
pub const BROWSE_LINKS: Text = own("页面里的链接", "頁面裡的連結", "Links on the page");
pub const BROWSE_NEED_ADDRESS: Text = own("先输入一个地址", "先輸入一個位址", "Type an address first");
pub const BROWSE_NEED_NETWORK: Text = own("先连上 Wi-Fi 才能打开网页", "先連上 Wi-Fi 才能開啟網頁", "Join a Wi-Fi network first");
pub const BROWSE_TABS_EMPTY: Text = own("还没有打开过页面。", "還沒有開啟過頁面。", "No page has been opened yet.");

pub const BROWSE_TAB_NEW: Text = own("新标签页", "新分頁", "New tab");
pub const BROWSE_TAB_CLOSE: Text = own("关闭", "關閉", "Close");
pub const BROWSE_TAB_UNDO: Text = own("撤销关闭的标签页", "復原關閉的分頁", "Reopen a closed tab");
pub const BROWSE_TAB_FULL: Text = own("标签页到上限了：最多 12 个", "分頁到上限了：最多 12 個", "No more tabs: twelve at most");
pub const BROWSE_TAB_NOTE: Text = own(
    "点一行换到那个标签页，点右边的「关闭」收起它。",
    "點一行換到那個分頁，點右邊的「關閉」收起它。",
    "A row brings that tab to the front; the word beside it closes it.",
);
pub const BROWSE_READING: Text = own("正文", "正文", "The page");
pub const BROWSE_OPEN_READER: Text = own("在阅读页看全文和链接", "在閱讀頁看全文和連結", "Read it all, and its links");
/// 隐身: the mark the address bar carries while it is on, and what the
/// menu's cell says it did.
pub const BROWSE_PRIVATE: Text = own("隐身", "隱身", "Private");
pub const BROWSE_PRIVATE_ON: Text = own("隐身已开，读过的页不再记进历史", "隱身已開，讀過的頁不再記進歷史", "Private is on: the pages read are not kept");
pub const BROWSE_PRIVATE_OFF: Text = own("隐身已关", "隱身已關", "Private is off");
/// The page that offers the files a page names.
pub const BROWSE_SNIFF: Text = own("嗅探", "嗅探", "Sniff");
pub const BROWSE_SNIFF_EMPTY: Text = own("这一页没有能拿走的文件。", "這一頁沒有能拿走的檔案。", "The page names no file to take.");
pub const BROWSE_SNIFF_NOTE: Text = own(
    "这一页里的压缩包、映像、安装包都列在这里；点一行就交给下载，落进 Download。",
    "這一頁裡的壓縮檔、映像、安裝包都列在這裡；點一行就交給下載，落進 Download。",
    "The archives, images and packages the page names are listed here; a row hands that file to the downloads, which keep it in Download."
);
pub const BROWSE_SNIFF_STARTED: Text = own("已放进下载，存成 ", "已放進下載，存成 ", "Handed to the downloads as ");

/// The page that says what the blocker takes out, and what it counts.
pub const BROWSE_ADS: Text = own("广告拦截", "廣告攔截", "Ad blocking");
pub const BROWSE_ADS_BLOCK: Text = own("拦截广告与统计链接", "攔截廣告與統計連結", "Block ad and counting links");
pub const BROWSE_ADS_SITE: Text = own("这个网站不拦", "這個網站不攔", "Leave this site alone");
pub const BROWSE_ADS_COUNT: Text = own("已经拦下", "已經攔下", "Taken out so far");
pub const BROWSE_ADS_CLEAR: Text = own("清除计数", "清除計數", "Clear the count");
pub const BROWSE_ADS_HERE: Text = own("这一页拦下 ", "這一頁攔下 ", "Taken out of this page: ");
pub const BROWSE_ADS_CLEARED: Text = own("计数已清零", "計數已清零", "The count is back to none");
pub const BROWSE_ADS_NEED_SITE: Text = own("先打开一个网页，才能给它开例外。", "先開啟一個網頁，才能給它開例外。", "Open a page first to make an exception of its site.");
pub const BROWSE_ADS_NOTE: Text = own(
    "名单随程序写在里面：几十个广告与统计的域名。被拦掉的是指向它们的链接，点不到，也进不了嗅探；页面上的文字一行不改。",
    "名單隨程式寫在裡面：幾十個廣告與統計的網域。被攔掉的是指向它們的連結，點不到，也進不了嗅探；頁面上的文字一行不改。",
    "The list is written into the build: a few dozen ad and counting hosts. What a link to one of them is taken out of the page, so it cannot be touched or sniffed; no line of the page's text is changed."
);

/// The pages whose sites are treated in ways of their own.
pub const BROWSE_SITES: Text = own("网站设定", "網站設定", "Site settings");
pub const BROWSE_SITES_NOTE: Text = own(
    "这里每一项只对那一个网站生效，别的网站照旧。",
    "這裡每一項只對那一個網站生效，別的網站照舊。",
    "Each of these holds for that one site; every other site is treated as before."
);
pub const BROWSE_SITES_EMPTY: Text = own(
    "还没有单独对待的网站。打开一个网页，再点下面的按钮，它就加进来。",
    "還沒有單獨對待的網站。打開一個網頁，再點下面的按鈕，它就加進來。",
    "No site is treated in a way of its own yet. Open a page, then touch the button below to add its site."
);
pub const BROWSE_SITE_ADD: Text = own("把当前网站加进来", "把目前網站加進來", "Add this site");
pub const BROWSE_SITE_NEED_ADDRESS: Text = own("先打开一个网页，再加进来。", "先開啟一個網頁，再加進來。", "Open a page first, then add its site.");
pub const BROWSE_SITE_IDENTITY_SAME: Text = own("跟浏览器一样", "跟瀏覽器一樣", "As the browser is");
pub const BROWSE_SITE_READER: Text = own("用阅读模式打开", "用閱讀模式開啟", "Open in the reader");
pub const BROWSE_SITE_PRIVATE: Text = own("不记进历史", "不記進歷史", "Keep out of the history");
pub const BROWSE_SITE_FORGET: Text = own("不再单独对待", "不再單獨對待", "Treat it as any other site");
pub const BROWSE_SITE_GONE: Text = own("这个网站不再单独对待了", "這個網站不再單獨對待了", "That site is treated as any other again");

/// The page that reads the pages saved into the downloads again.
pub const BROWSE_OFFLINE: Text = own("离线页面", "離線頁面", "Offline pages");
pub const BROWSE_OFFLINE_EMPTY: Text = own(
    "Download 里还没有存下来的网页。在网页的菜单里点「保存网页」，就会存到这里。",
    "Download 裡還沒有存下來的網頁。在網頁的選單裡點「儲存網頁」，就會存到這裡。",
    "No page has been saved into Download yet. The menu's Save page keeps one there."
);
pub const BROWSE_OFFLINE_WHY: Text = own("Download 读不到：", "Download 讀不到：", "Download could not be read: ");
pub const BROWSE_OFFLINE_CLOSED: Text = own(
    "存储还没打开：先在主页打开数据分区，再回来看这里存下的网页。",
    "儲存還沒開啟：先在首頁開啟資料分區，再回來看這裡存下的網頁。",
    "Storage is not open: open the data partition from the home page, then come back to the pages kept here."
);
pub const BROWSE_OFFLINE_TOO_BIG: Text = own("这一页太大，读不进来了。", "這一頁太大，讀不進來了。", "The page is too large to read.");
pub const BROWSE_OFFLINE_NOTE: Text = own(
    "这些是「保存网页」存进 Download 的 HTML，点一行就读出来，不用联网。",
    "這些是「儲存網頁」存進 Download 的 HTML，點一行就讀出來，不用連網。",
    "These are the HTML pages Save page keeps in Download; a row reads one without the network."
);

/// The page that picks what a site is told this browser is.
pub const BROWSE_IDENTITY: Text = own("浏览器标识", "瀏覽器識別", "Identity");
pub const BROWSE_IDENTITY_NONE: Text = own("不发送标识，网站只看到地址和这一次访问。", "不送出識別，網站只看到位址和這一次造訪。", "No identity is sent: the site sees the address, and the visit.");

/// What the browser is taken as, in the words this build keeps to.
pub const BROWSE_TERMS: Text = own("使用协议", "使用條款", "Terms");
pub const BROWSE_TERMS_PARA: [Text; 3] = [
    own(
        "Skyward 里的浏览器是恢复模式下的一件工具：它把网页的文字和链接读回来给你看，网页里的脚本不跑。它不替你登录，也不替你提交表单。",
        "Skyward 裡的瀏覽器是恢復模式下的一件工具：它把網頁的文字和連結讀回來給你看，網頁裡的腳本不跑。它不替你登入，也不替你送出表單。",
        "The browser in Skyward is a tool of the recovery: it reads a page's words and links back for you, and runs none of its scripts. It signs nothing in for you and submits no form."
    ),
    own(
        "读什么由你定。读回来的内容仍归原网站，Skyward 不替你转存、转发或再发布，保存下来的那一份只放在这台设备的 Download 里。",
        "讀什麼由你定。讀回來的內容仍歸原網站，Skyward 不替你轉存、轉發或再發布，儲存下來的那一份只放在這台裝置的 Download 裡。",
        "What is read is up to you. What comes back still belongs to the site it came from: Skyward keeps no copy for anyone else, and the one saved stays in this device's Download."
    ),
    own(
        "这一页没有账号，也没有云端。关掉恢复模式，书签、历史、外观这些记在内存里的东西就没了；要留下，得等它们写到 /metadata/skyward 的那一天。",
        "這一頁沒有帳號，也沒有雲端。關掉恢復模式，書籤、歷史、外觀這些記在記憶體裡的東西就沒了；要留下，得等它們寫到 /metadata/skyward 的那一天。",
        "There is no account here and no cloud. Leaving the recovery takes the bookmarks, the history and the look with it, since they live in memory until the day they are written to /metadata/skyward."
    ),
];

/// What the browser does with what it is told.
pub const BROWSE_PRIVACY: Text = own("隐私政策", "隱私政策", "Privacy policy");
pub const BROWSE_PRIVACY_PARA: [Text; 4] = [
    own(
        "除了你让它打开的那一页，浏览器不发别的请求：没有统计，没有广告，也没有崩溃上报。",
        "除了你讓它打開的那一頁，瀏覽器不送別的請求：沒有統計，沒有廣告，也沒有當機回報。",
        "Past the page it is told to open, the browser sends nothing: no telemetry, no ads, no crash reports."
    ),
    own(
        "书签、历史、下载记录和剪贴板都只在这台设备上：内存里，和 /metadata/skyward 的两个文本文件。",
        "書籤、歷史、下載記錄和剪貼簿都只在這一台裝置上：記憶體裡，和 /metadata/skyward 的兩個文字檔。",
        "Bookmarks, history, the download list and the clipboard stay on this device: in memory, and in the two text files under /metadata/skyward."
    ),
    own(
        "隐身打开时，读过的页不进历史，地址栏前面挂一个“隐身”的标记，关掉就照旧。清除数据页能把上面这些一次清掉，下载记录只清表，已经落进 Download 的文件不动。",
        "隱身打開時，讀過的頁不進歷史，網址列前面掛一個「隱身」的標記，關掉就照舊。清除資料頁能把上面這些一次清掉，下載記錄只清表，已經落進 Download 的檔案不動。",
        "With 隐身 on, a page read is kept out of the history and the address bar wears a small tag; off again, it is kept as before. The clear-data page empties all of that at once, though the download list is only a list: the files already in Download stay."
    ),
    own(
        "网站能看到的只有你的 IP 和浏览器标识，也就是它自己记下的那一次访问。",
        "網站能看到的只有你的 IP 和瀏覽器識別，也就是它自己記下的那一次造訪。",
        "What a site sees is your address and the browser's identity, which is the visit it writes down and nothing more."
    ),
];

/// The page that clears what the browser kept.
pub const BROWSE_CLEAR: Text = own("清除数据", "清除資料", "Clear data");
pub const BROWSE_CLEAR_BOOKMARKS: Text = own("书签", "書籤", "Bookmarks");
pub const BROWSE_CLEAR_DOWNLOADS: Text = own("下载记录", "下載記錄", "Download list");
pub const BROWSE_CLEAR_CLIP: Text = own("剪贴板", "剪貼簿", "Clipboard");
pub const BROWSE_CLEAR_NOTE: Text = own(
    "下载记录只清掉这张表，已经落进 Download 的文件不动；书签和剪贴板清掉就没了。",
    "下載記錄只清掉這張表，已經落進 Download 的檔案不動；書籤和剪貼簿清掉就沒了。",
    "Clearing the download list leaves the files in Download as they are; bookmarks and the clipboard go for good."
);
pub const BROWSE_CLEAR_DO: Text = own("清除", "清除", "Clear");
pub const BROWSE_CLEARED: Text = own("已清除所选", "已清除所選", "What was ticked is cleared");
pub const BROWSE_CLEAR_NONE: Text = own("一项都没选", "一項都沒選", "Nothing is ticked");

pub const BROWSE_BOOKMARKS: Text = own("书签", "書籤", "Bookmarks");
pub const BROWSE_HISTORY: Text = own("历史", "歷史", "History");
pub const BROWSE_DOWNLOADS: Text = own("下载", "下載", "Downloads");
pub const BROWSE_ADD_BOOKMARK: Text = own("添加书签", "新增書籤", "Add bookmark");
pub const BROWSE_KEEP: Text = own("书签、历史与下载", "書籤、歷史與下載", "Bookmarks, history and downloads");
pub const BROWSE_DROP: Text = own("移除", "移除", "Remove");
pub const BROWSE_BOOKMARKS_EMPTY: Text = own("还没有书签：读到一页时点「添加书签」，它就在这里。", "還沒有書籤：讀到一頁時點「新增書籤」，它就在這裡。", "No bookmarks yet: a page open, tap Add bookmark, and it is kept here.");
pub const BROWSE_HISTORY_EMPTY: Text = own("还没有读过网页。", "還沒有讀過網頁。", "No page has been read yet.");
pub const BROWSE_CLEAR_HISTORY: Text = own("清除历史", "清除歷史", "Clear history");
pub const BROWSE_DOWNLOADS_EMPTY: Text = own("还没有下载任务。", "還沒有下載任務。", "No downloads yet.");
pub const BROWSE_TO_DOWNLOADS: Text = own("打开 SkyDownload", "開啟 SkyDownload", "Open SkyDownload");
pub const BROWSE_BOOKMARKED: Text = own("已加入书签", "已加入書籤", "Bookmarked");
pub const BROWSE_BOOKMARKED_ALREADY: Text = own("已在书签中", "已在書籤中", "Already bookmarked");
pub const BROWSE_HISTORY_CLEARED: Text = own("历史已清除", "歷史已清除", "History cleared");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;
    use crate::app::Slider;
    use skyward_net::browse::Link;

    fn page() -> Page {
        Page {
            url: "http://example.com".into(),
            title: "Example".into(),
            text: vec!["A page of words.".into()],
            links: vec![Link { name: "More".into(), url: "http://example.com/more".into() }],
        }
    }

    #[test]
    fn the_bar_takes_a_bare_name_and_the_page_read_is_shown() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserMin, W, H, PPD);
        app.state.wlan = Some(connected("Skyward"));
        app.state.browser.url = "example.com".into();
        assert_eq!(tap(&mut app, &f, &i, Action::BrowseStart), vec![Effect::Browse { url: "http://example.com".into(), ua: identity(0).ua.into() }]);
        assert!(app.state.browser.opening, "the page is being read");
        app.browsed("http://example.com".into(), Ok(page()));
        assert!(!app.state.browser.opening);
        assert_eq!(app.state.browser.history, ["http://example.com"]);
        app.open(Screen::BrowserReader);
        let frame = app.frame(&f, &i);
        assert!(
            frame.hits.iter().any(|h| h.action == Action::BrowseLink(0)),
            "a link on the page is a tap away"
        );
    }

    #[test]
    fn the_address_copied_is_kept_and_pastes_over_the_one_typed() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserMin, W, H, PPD);
        app.state.browser.url = "http://example.com/a".into();
        app.refresh();
        assert_eq!(tap(&mut app, &f, &i, Action::ClipCopy), vec![Effect::ClipWrite("http://example.com/a".into())]);
        assert_eq!(app.state.clipboard, "http://example.com/a", "the text copied is what a page pastes");
        app.state.browser.url = "exa".into();
        tap(&mut app, &f, &i, Action::ClipPaste);
        assert_eq!(app.state.browser.url, "http://example.com/a", "an address pasted takes the place of what was typed");
    }

    #[test]
    fn the_pill_offers_pasting_only_where_there_is_what_was_copied() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserMin, W, H, PPD);
        assert!(!app.frame(&f, &i).hits.iter().any(|h| h.action == Action::ClipPaste), "nothing copied, nothing to paste");
        app.set_clipboard("http://example.com".into());
        assert!(app.frame(&f, &i).hits.iter().any(|h| h.action == Action::ClipPaste), "the pill takes the text copied");
        app.set_clipboard(String::new());
        let before = app.state.browser.url.clone();
        assert!(!app.frame(&f, &i).hits.iter().any(|h| h.action == Action::ClipPaste));
        assert_eq!(app.state.browser.url, before, "an empty clipboard changes nothing");
    }

    #[test]
    fn an_entry_path_copied_is_the_one_pasted_elsewhere() {
        let (f, i) = (fonts(), info());
        let mut app = in_sdcard(&f, &i);
        app.state.file = Some(entry("note.txt", FileKind::File));
        app.state.asking_delete = false;
        app.open(Screen::FileInfo);
        assert_eq!(tap(&mut app, &f, &i, Action::ClipCopy), vec![Effect::ClipWrite("/sdcard/note.txt".into())]);
        assert_eq!(app.state.clipboard, "/sdcard/note.txt");
    }

    /// The index of the menu cell that stands for `act`.
    fn cell(act: MenuAct) -> usize {
        MENU.iter()
            .enumerate()
            .flat_map(|(r, row)| row.iter().enumerate().map(move |(c, item)| (r * MENU_COLS + c, item)))
            .find(|(_, item)| item.act == act)
            .expect("the cell in the menu")
            .0
    }

    #[test]
    fn 隐身_keeps_the_pages_read_out_of_history() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.open(Screen::BrowserMenu);
        app.refresh();
        let k = cell(MenuAct::Private);
        app.state.menu_page = k / (MENU_COLS * MENU_ROWS);
        app.refresh();
        tap(&mut app, &f, &i, Action::MenuDo(k));
        assert!(app.state.private, "隐身 is on");
        assert_ne!(app.screen(), Screen::BrowserMenu, "and the menu is put away");
        app.browsed("http://example.com".into(), Ok(page()));
        assert!(app.state.browser.history.is_empty(), "the page read is not kept");
        // Off again, and what is read next is kept as before.
        app.act(Action::BrowsePrivate, 1_000);
        assert!(!app.state.private);
        app.browsed("http://example.org".into(), Ok(page()));
        assert_eq!(app.state.browser.history, vec!["http://example.org".to_string()]);
    }

    #[test]
    fn the_clear_page_clears_what_is_ticked_and_nothing_else() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.state.data = Data::Open;
        app.browsed("http://example.com".into(), Ok(page()));
        app.state.browser.bookmark();
        app.state.clipboard = "抄下来的话".into();
        app.state.dl.tasks.push(crate::app::DlTask {
            id: 9,
            url: "http://e.com/a.zip".into(),
            name: "a.zip".into(),
            pieces: 4,
            progress: None,
            rate: 0,
            end: None,
            stopping: false,
            running: false,
        });
        app.open(Screen::BrowserClear);
        app.refresh();
        // Only the history is ticked as the page opens; the downloads are
        // ticked by hand, and clearing takes both.
        tap(&mut app, &f, &i, Action::ClearPick(2));
        let fx = tap(&mut app, &f, &i, Action::ClearDo);
        assert!(app.state.browser.history.is_empty(), "the history went");
        assert!(app.state.dl.tasks.is_empty(), "and the download list as well");
        assert_eq!(app.state.browser.bookmarks.len(), 1, "the bookmarks were not ticked, and stay");
        assert_eq!(app.state.clipboard, "抄下来的话", "nor the clipboard");
        assert!(fx.is_empty(), "the clipboard was not ticked, so nothing was written");
        assert_ne!(app.screen(), Screen::BrowserClear, "the page is put away");
    }

    #[test]
    fn clearing_nothing_says_so_and_stays() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserClear, W, H, PPD);
        app.state.clear = [false; 4];
        app.refresh();
        tap(&mut app, &f, &i, Action::ClearDo);
        assert_eq!(app.screen(), Screen::BrowserClear, "the page stays");
        assert_eq!(toast(&app), Some("一项都没选"));
    }

    #[test]
    fn a_file_is_named_by_the_link_where_the_link_names_it() {
        assert_eq!(named_file("rom.zip").as_deref(), Some("rom.zip"));
        assert_eq!(named_file("twrp.img").as_deref(), Some("twrp.img"), "an image is a file too");
        assert_eq!(named_file("example.com"), None, "a dot alone does not make a name");
        assert_eq!(named_file("the whole page.html"), None, "room between the parts is words, not a name");
        assert_eq!(named_file("a/b.zip"), None, "a name holds no path");
    }

    #[test]
    fn a_link_naming_a_file_is_what_the_sniff_page_offers() {
        assert!(sniffable("https://a.example.com/dl/rom.zip"), "a zip is a file");
        assert!(sniffable("https://a.example.com/dl/rom.ZIP?x=1"), "even with a query, and in any case");
        assert!(sniffable("https://a.example.com/twrp.img"), "so is an image");
        assert!(!sniffable("https://a.example.com/thread-1-1.html"), "a page is not");
        assert!(!sniffable("https://a.example.com/zip"), "nor a folder by that name");
    }

    #[test]
    fn the_sniff_page_hands_the_file_picked_to_the_downloads() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.state.data = Data::Open;
        app.browsed("http://example.com".into(), Ok(Page { links: vec![
            Link { name: "More".into(), url: "http://example.com/more".into() },
            Link { name: "rom.zip".into(), url: "http://example.com/dl/rom.zip".into() },
        ], ..page() }));
        app.open(Screen::BrowserSniff);
        app.refresh();
        assert_eq!(app.state.browser.sniffed().len(), 1, "the zip the page names is offered");
        let fx = tap(&mut app, &f, &i, Action::SniffGet(0));
        assert_eq!(app.state.dl.tasks.len(), 1);
        assert_eq!(app.state.dl.tasks[0].name, "rom.zip");
        assert!(
            matches!(fx.last(), Some(Effect::DlStart { path, .. }) if path == "Download/rom.zip"),
            "it goes into the downloads folder"
        );
    }

    #[test]
    fn the_identity_picked_is_the_one_a_page_is_asked_for_under() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.open(Screen::BrowserIdentity);
        app.refresh();
        tap(&mut app, &f, &i, Action::IdentityPick(2));
        assert_eq!(app.state.identity, 2, "the third identity is worn");
        assert_ne!(app.screen(), Screen::BrowserIdentity, "and the list is put away");
        assert_eq!(
            app.browse_to("http://example.com".into()),
            vec![Effect::Browse { url: "http://example.com".into(), ua: identity(2).ua.into() }],
            "the page is asked for under it"
        );
    }

    #[test]
    fn the_last_identity_sends_nothing_at_all() {
        assert_eq!(identity(IDENTITIES.len() - 1).ua, "", "no identity, no header");
    }

    #[test]
    fn the_about_group_opens_the_three_pages_it_names() {
        let (f, i) = (fonts(), info());
        for (k, screen) in [(1, Screen::BrowserTerms), (2, Screen::BrowserPrivacy), (3, Screen::License)] {
            let mut app = App::new(Screen::BrowserSet(4), W, H, PPD);
            tap(&mut app, &f, &i, Action::SetRow(k));
            assert_eq!(app.screen(), screen, "row {k} opens its page");
        }
    }

    #[test]
    fn a_saved_page_is_named_after_its_title_or_its_host() {
        assert_eq!(save_name("Example", "http://example.com"), "Example.html");
        assert_eq!(save_name("a/b:c*d?", "http://example.com"), "abcd.html", "what a name may not hold comes off");
        assert_eq!(save_name("  ", "https://bbs.gfan.com/forum-2-1.html"), "bbs.gfan.com.html", "a page with no title is named after its host");
    }

    #[test]
    fn saving_a_page_hands_it_to_the_downloads() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.state.data = Data::Open;
        app.browsed("http://example.com".into(), Ok(page()));
        app.refresh();
        let fx = app.browse_save(0);
        assert_eq!(app.state.dl.tasks.len(), 1, "the page is a download now");
        assert_eq!(app.state.dl.tasks[0].name, "Example.html");
        assert_eq!(app.state.dl.tasks[0].url, "http://example.com", "its source, whole");
        assert!(
            matches!(fx.last(), Some(Effect::DlStart { path, .. }) if path == "Download/Example.html"),
            "and it goes into the downloads folder"
        );
        assert_eq!(toast(&app), Some(format!("已放进下载，存成 Example.html").as_str()));
    }

    /// A page with one link on a counting host, and one that is not.
    fn counted_page() -> Page {
        Page {
            url: "http://example.com".into(),
            title: "Example".into(),
            text: vec!["A page of words.".into()],
            links: vec![
                Link { name: "More".into(), url: "http://example.com/more".into() },
                Link { name: "Ad".into(), url: "https://ads.doubleclick.net/a.gif".into() },
                Link { name: "Count".into(), url: "https://www.google-analytics.com/collect".into() },
            ],
        }
    }

    #[test]
    fn a_page_read_from_a_file_opens_in_the_reader() {
        let mut app = App::new(Screen::BrowserOffline, W, H, PPD);
        app.state.data = Data::Open;
        app.browsed("file:///sdcard/Download/a.html".into(), Ok(page()));
        assert_eq!(app.screen(), Screen::BrowserReader, "a page from a file has nothing around it to show");
    }

    #[test]
    fn a_new_tab_leaves_the_one_before_it_whole() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserTabs, W, H, PPD);
        app.browsed("http://example.com".into(), Ok(page()));
        tap(&mut app, &f, &i, Action::TabNew);
        assert_eq!(app.state.browser.tabs.len(), 2, "another tab is open");
        assert_eq!(app.state.browser.at, 1, "and it is the one in front");
        assert!(app.state.browser.url.is_empty(), "with nothing in its bar yet");
        assert_eq!(app.state.browser.tabs[0].url, "http://example.com", "the first keeps its page");
        assert_eq!(app.state.browser.tabs[0].page.as_ref().unwrap().as_ref().unwrap().title, "Example");

        app.browsed("http://bbs.gfan.com".into(), Ok(page()));
        tap(&mut app, &f, &i, Action::TabOpen(0));
        assert_eq!(app.state.browser.url, "http://example.com", "back in the first tab");
        assert_eq!(app.state.browser.here().unwrap().title, "Example", "with its page");
        assert_eq!(app.state.browser.tabs[1].url, "http://bbs.gfan.com", "and the second kept its own");
    }

    #[test]
    fn closing_a_tab_moves_to_its_neighbour() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserTabs, W, H, PPD);
        app.browsed("http://example.com".into(), Ok(page()));
        tap(&mut app, &f, &i, Action::TabNew);
        app.browsed("http://bbs.gfan.com".into(), Ok(page()));
        tap(&mut app, &f, &i, Action::TabClose(1));
        assert_eq!(app.state.browser.tabs.len(), 1, "one tab is left");
        assert_eq!(app.state.browser.url, "http://example.com", "and it is the one before");
        assert_eq!(app.state.browser.closed.len(), 1, "the one closed is kept");

        tap(&mut app, &f, &i, Action::TabClose(0));
        assert_eq!(app.state.browser.tabs.len(), 1, "the last tab is emptied, not closed");
        assert!(app.state.browser.url.is_empty());
        assert!(app.state.browser.here().is_none());
    }

    #[test]
    fn the_tab_closed_last_comes_back() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserTabs, W, H, PPD);
        app.browsed("http://example.com".into(), Ok(page()));
        tap(&mut app, &f, &i, Action::TabNew);
        app.browsed("http://bbs.gfan.com".into(), Ok(page()));
        tap(&mut app, &f, &i, Action::TabClose(1));
        tap(&mut app, &f, &i, Action::TabUndo);
        assert_eq!(app.state.browser.tabs.len(), 2);
        assert_eq!(app.state.browser.url, "http://bbs.gfan.com", "the tab comes back in front");
        assert_eq!(app.state.browser.here().unwrap().title, "Example", "with its page");
    }

    #[test]
    fn back_walks_the_tab_it_is_in() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.browsed("http://example.com".into(), Ok(page()));
        app.browsed("http://example.com/two".into(), Ok(page()));
        assert!(app.state.browser.can_go_back(), "two addresses walked");
        tap(&mut app, &f, &i, Action::BrowseBack);
        assert_eq!(app.state.browser.url, "http://example.com", "back where it came from");
        assert!(!app.state.browser.can_go_back(), "and no further");
        assert!(app.state.browser.at_tab().hist.len() == 1, "the way back is walked once");
    }

    #[test]
    fn a_page_that_answers_for_a_tab_left_behind_stays_there() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserTabs, W, H, PPD);
        app.browsed("http://example.com".into(), Ok(page()));
        tap(&mut app, &f, &i, Action::TabNew);
        // The first tab is asked for another page, and the bar moves on
        // before it answers.
        app.state.browser.tabs[0].url = "http://example.com/slow".into();
        app.state.browser.tabs[0].page = None;
        app.browsed("http://bbs.gfan.com".into(), Ok(page()));
        app.browsed("http://example.com/slow".into(), Ok(page()));
        assert_eq!(app.state.browser.url, "http://bbs.gfan.com", "the tab in front keeps its page");
        assert_eq!(app.state.browser.tabs[0].url, "http://example.com/slow", "the one behind takes its own");
        assert!(app.state.browser.tabs[0].page.is_some());
    }

    #[test]
    fn the_tabs_page_lists_what_is_open() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserTabs, W, H, PPD);
        app.browsed("http://example.com".into(), Ok(page()));
        app.tab_new(0);
        app.browsed("http://bbs.gfan.com".into(), Ok(page()));
        let frame = app.frame(&f, &i);
        let rows: Vec<_> = frame.hits.iter().filter(|hit| matches!(hit.action, Action::TabOpen(_))).collect();
        assert_eq!(rows.len(), 2, "a row for each tab");
        assert!(frame.hits.iter().any(|hit| hit.action == Action::TabNew), "and one to open another");
    }

    #[test]
    fn a_link_on_a_counting_host_is_taken_out_of_the_page() {
        assert!(ad_link("https://ads.doubleclick.net/a.gif"), "an ad host");
        assert!(ad_link("https://www.google-analytics.com/collect"), "a counting one, under its own name");
        assert!(!ad_link("https://example.com/doubleclick.net"), "a path is not a host");
        assert!(!ad_link("https://notdoubleclick.net/a"), "nor a name that only ends alike");

        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.browsed("http://example.com".into(), Ok(counted_page()));
        let page = app.state.browser.here().expect("the page is kept");
        assert_eq!(page.links.len(), 1, "the two on those hosts are gone");
        assert_eq!(page.links[0].name, "More");
        assert_eq!(app.state.blocked, 2, "and counted");
        assert_eq!(app.state.blocked_here, 2, "of this page's own");
        assert_eq!(page.text, ["A page of words."], "the page's text is left as it was");
    }

    #[test]
    fn the_blocker_off_takes_nothing_out() {
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.state.adblock = false;
        app.browsed("http://example.com".into(), Ok(counted_page()));
        assert_eq!(app.state.browser.here().unwrap().links.len(), 3);
        assert_eq!(app.state.blocked, 0);
    }

    #[test]
    fn a_site_let_through_keeps_its_links() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserAds, W, H, PPD);
        app.state.browser.url = "http://example.com".into();
        app.refresh();
        tap(&mut app, &f, &i, Action::AdsSite);
        assert_eq!(app.state.ads_ok, ["example.com"], "the site is let through");
        app.browsed("http://example.com".into(), Ok(counted_page()));
        assert_eq!(app.state.browser.here().unwrap().links.len(), 3, "and keeps what it names");
        assert_eq!(app.state.blocked, 0);
    }

    #[test]
    fn the_count_is_put_back_to_none() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserAds, W, H, PPD);
        app.browsed("http://example.com".into(), Ok(counted_page()));
        assert_eq!(app.state.blocked, 2);
        tap(&mut app, &f, &i, Action::AdsClear);
        assert_eq!((app.state.blocked, app.state.blocked_here), (0, 0));
        assert_eq!(toast(&app), Some("计数已清零"));
    }

    #[test]
    fn the_advanced_group_opens_the_blocker_s_page() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserSettings, W, H, PPD);
        app.open(Screen::BrowserSet(3));
        app.refresh();
        tap(&mut app, &f, &i, Action::SetRow(0));
        assert_eq!(app.screen(), Screen::BrowserAds, "the ad blocking row opens its page");
    }

    #[test]
    fn a_host_is_read_from_an_address() {
        assert_eq!(host_of("https://BBS.Gfan.com:8443/forum-2-1.html?x=1"), "bbs.gfan.com", "no scheme, port or path");
        assert_eq!(host_of("http://user@example.com/a"), "example.com", "and no name before an at sign");
        assert_eq!(host_of("example.com/a"), "example.com", "an address typed without a scheme");
        assert_eq!(host_of(""), "");
    }

    #[test]
    fn a_site_kept_asks_for_its_pages_under_its_own_identity() {
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.state.browser.url = "http://example.com".into();
        app.state.sites = vec![Site { host: "example.com".into(), identity: Some(2), reader: false, private: false }];
        app.state.identity = 0;
        assert_eq!(
            app.browse_to("http://example.com/a".into()),
            vec![Effect::Browse { url: "http://example.com/a".into(), ua: identity(2).ua.into() }],
            "the site's identity, not the browser's"
        );
        assert_eq!(
            app.browse_to("http://other.example/b".into()),
            vec![Effect::Browse { url: "http://other.example/b".into(), ua: identity(0).ua.into() }],
            "and any other site is asked for under the browser's own"
        );
    }

    #[test]
    fn a_site_kept_out_of_the_history_leaves_none() {
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.state.sites = vec![Site { host: "example.com".into(), identity: None, reader: false, private: true }];
        app.browsed("http://example.com/a".into(), Ok(page()));
        assert!(app.state.browser.history.is_empty(), "the site's pages are not kept");
        app.browsed("http://other.example/b".into(), Ok(page()));
        assert_eq!(app.state.browser.history, ["http://other.example/b"], "others still are");
    }

    #[test]
    fn a_site_read_in_the_reader_opens_it() {
        let mut app = App::new(Screen::BrowserMin, W, H, PPD);
        app.state.sites = vec![Site { host: "example.com".into(), identity: None, reader: true, private: false }];
        app.browsed("http://example.com/a".into(), Ok(page()));
        assert_eq!(app.screen(), Screen::BrowserReader, "the page is read with nothing around it");
    }

    #[test]
    fn the_site_added_is_the_one_the_bar_names() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserSites, W, H, PPD);
        app.state.browser.url = "https://bbs.gfan.com/forum-2-1.html".into();
        app.refresh();
        let fx = tap(&mut app, &f, &i, Action::SiteAdd);
        assert!(fx.is_empty(), "no work for the runtime");
        assert_eq!(app.state.sites.len(), 1);
        assert_eq!(app.state.sites[0].host, "bbs.gfan.com");
        assert_eq!(app.screen(), Screen::BrowserSite(0), "and its page is opened");
    }

    #[test]
    fn adding_the_same_site_again_keeps_one() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserSites, W, H, PPD);
        app.state.browser.url = "http://example.com/a".into();
        app.refresh();
        tap(&mut app, &f, &i, Action::SiteAdd);
        // The site's page was opened over the list; the list is gone back to
        // before the same site is added again.
        app.open(Screen::BrowserSites);
        app.state.browser.url = "http://example.com/b".into();
        app.refresh();
        tap(&mut app, &f, &i, Action::SiteAdd);
        assert_eq!(app.state.sites.len(), 1, "one site, listed once");
    }

    #[test]
    fn a_site_s_identity_goes_round_and_back() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserSite(0), W, H, PPD);
        app.state.sites = vec![Site::new("example.com")];
        app.refresh();
        tap(&mut app, &f, &i, Action::SiteIdentity(0));
        assert_eq!(app.state.sites[0].identity, Some(0), "the first identity");
        for _ in 1..IDENTITIES.len() {
            tap(&mut app, &f, &i, Action::SiteIdentity(0));
        }
        assert_eq!(app.state.sites[0].identity, Some(IDENTITIES.len() - 1), "the last");
        tap(&mut app, &f, &i, Action::SiteIdentity(0));
        assert_eq!(app.state.sites[0].identity, None, "and back to the browser's own");
    }

    #[test]
    fn a_site_forgotten_is_treated_as_any_other() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserSites, W, H, PPD);
        app.state.sites = vec![Site::new("example.com"), Site::new("other.example")];
        app.open(Screen::BrowserSite(0));
        app.refresh();
        tap(&mut app, &f, &i, Action::SiteForget(0));
        assert_eq!(app.state.sites.len(), 1, "the site is let go");
        assert_eq!(app.state.sites[0].host, "other.example", "and the other stays");
        assert_eq!(app.screen(), Screen::BrowserSites, "the page is put away");
    }

    #[test]
    fn the_menu_s_site_cell_lists_the_sites() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.browsed("http://example.com".into(), Ok(page()));
        app.open(Screen::BrowserMenu);
        app.refresh();
        let k = MENU
            .iter()
            .enumerate()
            .flat_map(|(r, row)| row.iter().enumerate().map(move |(c, item)| (r * MENU_COLS + c, item)))
            .find(|(_, item)| matches!(item.act, MenuAct::Sites))
            .expect("a site settings cell in the menu")
            .0;
        app.state.menu_page = k / (MENU_COLS * MENU_ROWS);
        app.refresh();
        tap(&mut app, &f, &i, Action::MenuDo(k));
        assert_eq!(app.screen(), Screen::BrowserSites, "the cell opens the list");
    }

    /// A file in the downloads, as the runtime lists one.
    fn saved(name: &str, modified: i64) -> FileRow {
        FileRow { name: name.into(), kind: FileKind::File, size: 2048, modified, mode: 0o100644, uid: 0, gid: 0 }
    }

    #[test]
    fn the_offline_page_lists_the_pages_saved_in_the_downloads() {
        let mut app = App::new(Screen::BrowserOffline, W, H, PPD);
        app.state.data = Data::Open;
        app.set_offline(
            "/sdcard/Download".into(),
            Ok(vec![
                saved("rom.zip", 900),
                saved("news.html", 300),
                saved("blog.HTM", 700),
                FileRow { kind: FileKind::Folder { items: Some(2) }, ..saved("folder.html", 800) },
            ]),
        );
        let listed: Vec<&str> = app.state.offline.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(listed, ["blog.HTM", "news.html"], "the pages, the newest first, and no folder");
        assert_eq!(app.state.offline_why, None);
    }

    #[test]
    fn a_download_that_will_not_read_says_why_it_lists_nothing() {
        let mut app = App::new(Screen::BrowserOffline, W, H, PPD);
        app.set_offline("/sdcard/Download".into(), Err("no such folder".into()));
        assert!(app.state.offline.is_empty());
        assert_eq!(app.state.offline_why.as_deref(), Some("no such folder"));
        assert_eq!(app.state.offline_folder, "/sdcard/Download", "and the folder it looked in is kept");
    }

    #[test]
    fn a_page_saved_is_read_where_it_sits() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserOffline, W, H, PPD);
        app.state.data = Data::Open;
        app.set_offline("/sdcard/Download".into(), Ok(vec![saved("news.html", 300)]));
        let fx = tap(&mut app, &f, &i, Action::OfflineOpen(0));
        assert_eq!(fx, vec![Effect::OpenOffline("/sdcard/Download/news.html".into())], "the page is handed over to be read");
    }

    #[test]
    fn the_menu_s_offline_cell_opens_the_list_of_saved_pages() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.state.data = Data::Open;
        app.browsed("http://example.com".into(), Ok(page()));
        app.open(Screen::BrowserMenu);
        app.refresh();
        let k = MENU
            .iter()
            .enumerate()
            .flat_map(|(r, row)| row.iter().enumerate().map(move |(c, item)| (r * MENU_COLS + c, item)))
            .find(|(_, item)| matches!(item.act, MenuAct::Offline))
            .expect("an offline cell in the menu")
            .0;
        app.state.menu_page = k / (MENU_COLS * MENU_ROWS);
        app.refresh();
        let fx = tap(&mut app, &f, &i, Action::MenuDo(k));
        assert_eq!(app.screen(), Screen::BrowserOffline, "the cell opens the list");
        assert_eq!(fx, vec![Effect::ListOffline], "and storage being open, the downloads are listed");
    }

    #[test]
    fn the_menu_s_save_cell_keeps_the_page_read() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.state.data = Data::Open;
        app.browsed("http://example.com".into(), Ok(page()));
        app.open(Screen::BrowserMenu);
        app.refresh();
        let k = MENU
            .iter()
            .enumerate()
            .flat_map(|(r, row)| row.iter().enumerate().map(move |(c, item)| (r * MENU_COLS + c, item)))
            .find(|(_, item)| matches!(item.act, MenuAct::Save))
            .expect("a save cell in the menu")
            .0;
        app.state.menu_page = k / (MENU_COLS * MENU_ROWS);
        app.refresh();
        tap(&mut app, &f, &i, Action::MenuDo(k));
        assert_eq!(app.state.dl.tasks.len(), 1, "the cell saves the page");
        assert_ne!(app.screen(), Screen::BrowserMenu, "and the menu is put away");
    }

    #[test]
    fn a_link_held_long_offers_what_can_be_done_with_it() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.browsed("http://example.com".into(), Ok(page()));
        app.refresh();
        let (x, y) = spot(&mut app, &f, &i, Action::BrowseLink(0));
        app.touch(Touch::Down(x, y), &f, 0);
        assert_eq!(app.state.link_menu, None, "a finger down alone raises nothing");
        assert!(app.tick(LONG_PRESS_MS - 1).is_empty(), "not yet");
        assert_eq!(app.tick(LONG_PRESS_MS), vec![Effect::Haptic], "held long enough, the sheet rises with a tap of the motor");
        assert_eq!(app.state.link_menu, Some(0));
        app.touch(Touch::Up, &f, LONG_PRESS_MS);
        assert_eq!(app.state.link_menu, Some(0), "and letting go leaves it up");
        let frame = app.frame(&f, &i);
        assert!(frame.dock.is_some(), "the sheet is on the bottom edge");
        assert_eq!(
            tap(&mut app, &f, &i, Action::LinkCopyUrl),
            vec![Effect::ClipWrite("http://example.com/more".into())],
            "the address of the link kept to paste"
        );
        assert_eq!(app.state.clipboard, "http://example.com/more");
        assert_eq!(app.state.link_menu, None, "and the sheet put away");
    }

    #[test]
    fn the_sheet_tells_the_page_and_goes_away_on_its_own() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.browsed("http://example.com".into(), Ok(page()));
        app.state.link_menu = Some(0);
        app.refresh();
        tap(&mut app, &f, &i, Action::LinkInfo);
        assert_eq!(app.screen(), Screen::BrowserInfo, "the page is told of");
        assert_eq!(app.state.link_menu, None, "and the sheet put away");
        assert_eq!(app.state.browser.link(0).map(|link| link.name.as_str()), Some("More"));
        app.open(Screen::BrowserReader);
        app.state.link_menu = Some(0);
        app.refresh();
        tap(&mut app, &f, &i, Action::LinkMenuClose);
        assert_eq!(app.state.link_menu, None, "a tap above it puts it away");
    }

    #[test]
    fn a_bookmark_is_kept_once_and_dropped_where_it_is_shown() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserMin, W, H, PPD);
        app.state.browser.url = "http://example.com/a".into();
        app.refresh();
        tap(&mut app, &f, &i, Action::BookmarkAdd);
        assert_eq!(app.state.browser.bookmarks, ["http://example.com/a"]);
        tap(&mut app, &f, &i, Action::BookmarkAdd);
        assert_eq!(app.state.browser.bookmarks.len(), 1, "kept once, however often it is added");
        app.open(Screen::BrowserLists);
        tap(&mut app, &f, &i, Action::BookmarkDrop(0));
        assert!(app.state.browser.bookmarks.is_empty(), "the bookmark dropped is gone");
    }

    #[test]
    fn the_three_lists_are_a_tab_apart_and_all_history_goes_at_once() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserLists, W, H, PPD);
        app.state.browser.history = vec!["http://a.example".into(), "http://b.example".into()];
        app.refresh();
        tap(&mut app, &f, &i, Action::ListsTab(1));
        assert_eq!(app.state.lists, 1, "the history tab shows");
        tap(&mut app, &f, &i, Action::HistoryClear);
        assert!(app.state.browser.history.is_empty(), "every page read before goes");
    }

    #[test]
    fn the_downloads_list_shows_what_sky_download_holds() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserLists, W, H, PPD);
        app.state.lists = 2;
        app.state.dl.tasks.push(DlTask {
            id: 1,
            url: "http://example.com/a.zip".into(),
            name: "a.zip".into(),
            pieces: 4,
            progress: None,
            rate: 0,
            end: None,
            stopping: false,
            running: false,
        });
        let frame = app.frame(&f, &i);
        assert!(frame.hits.iter().any(|h| h.action == Action::Open(Screen::SkyDownload)), "a task opens SkyDownload");
    }

    #[test]
    fn the_look_group_opens_a_page_whose_sliders_shape_the_bar() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserSettings, W, H, PPD);
        tap(&mut app, &f, &i, Action::Open(Screen::BrowserSet(1)));
        tap(&mut app, &f, &i, Action::SetRow(0));
        assert_eq!(app.screen(), Screen::BrowserLook, "the look page opens");
        let frame = app.frame(&f, &i);
        let track = frame
            .hits
            .iter()
            .find(|h| h.action == Action::Slider(Slider::BarRound))
            .expect("a rounding slider on the page")
            .rect;
        let cy = track.y + track.h / 2.0;
        app.touch(Touch::Down(track.x + 1.0, cy), &f, 0);
        app.touch(Touch::Up, &f, 0);
        assert!(app.state.look.round < 0.05, "worked to its left end the bar goes square");
        app.touch(Touch::Down(track.x + track.w - 1.0, cy), &f, 0);
        app.touch(Touch::Up, &f, 0);
        assert!(app.state.look.round > 0.95, "and to its right end it is a pill again");
    }

    #[test]
    fn words_are_looked_up_and_an_address_is_read_as_one() {
        assert!(is_address("example.com/a"), "a name with a dot is an address");
        assert!(is_address("http://example.com"), "a scheme makes one too");
        assert!(!is_address("安卓 教程"), "words with a room between them are looked up");
        assert!(!is_address("安卓"), "and so is a name with no dot");
        assert_eq!(
            search_url(0, "安卓 教程"),
            "https://www.bing.com/search?q=%E5%AE%89%E5%8D%93+%E6%95%99%E7%A8%8B",
            "words go in the address escaped"
        );
    }

    #[test]
    fn the_engine_chosen_is_where_words_go() {
        let mut app = App::new(Screen::SkyBrowser, W, H, PPD);
        app.state.browser.url = "安卓 教程".into();
        assert_eq!(
            app.browse_typed(),
            vec![Effect::Browse { url: "https://www.bing.com/search?q=%E5%AE%89%E5%8D%93+%E6%95%99%E7%A8%8B".into(), ua: identity(0).ua.into() }],
            "words go to the engine taken"
        );
        app.state.engine = 2;
        app.state.browser.url = "安卓 教程".into();
        assert_eq!(
            app.browse_typed(),
            vec![Effect::Browse { url: "https://www.google.com/search?q=%E5%AE%89%E5%8D%93+%E6%95%99%E7%A8%8B".into(), ua: identity(0).ua.into() }],
            "another engine is another address"
        );
        app.state.browser.url = "example.com/a".into();
        assert_eq!(app.browse_typed(), vec![Effect::Browse { url: "http://example.com/a".into(), ua: identity(0).ua.into() }], "an address is read as one");
    }

    #[test]
    fn the_engine_row_opens_the_four_and_the_one_picked_shows() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserSet(0), W, H, PPD);
        app.refresh();
        tap(&mut app, &f, &i, Action::SetRow(0));
        assert_eq!(app.state.set_choice, Some(0), "the engines open over the row");
        tap(&mut app, &f, &i, Action::SetPick(3));
        assert_eq!(app.state.engine, 3, "DuckDuckGo is taken");
        assert_eq!(app.state.set_choice, None, "and the choices close");
        tap(&mut app, &f, &i, Action::SetRow(0));
        let frame = app.frame(&f, &i);
        let offered = frame.hits.iter().filter(|h| matches!(h.action, Action::SetPick(_))).count();
        assert_eq!(offered, ENGINES.len(), "the four engines are offered again");
    }

    #[test]
    fn a_setting_not_built_yet_says_so() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserSet(0), W, H, PPD);
        tap(&mut app, &f, &i, Action::SetRow(1));
        assert_eq!(app.screen(), Screen::BrowserSet(0), "the page stays");
        assert_eq!(toast(&app), Some(app.state.lang.pick(BROWSE_SOON)));
    }

    #[test]
    fn a_page_that_could_not_be_read_says_why() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.browsed("http://example.com".into(), Err("the server answered 404".into()));
        assert_eq!(app.state.browser.failed(), Some("the server answered 404"));
        app.frame(&f, &i);
    }
}
