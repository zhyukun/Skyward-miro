//! Pages read over the network: the address in the bar, the page that
//! answered, and the pages shown before.

use super::*;
use crate::app::own;
use skyward_net::browse::{address, Page};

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
}

impl Browser {
    pub fn new() -> Browser {
        Browser { url: String::new(), page: None, opening: false, history: Vec::new() }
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
    pub(super) fn browse_typed(&mut self) -> Vec<Effect> {
        let Some(url) = address(&self.state.browser.url) else { return Vec::new() };
        self.browse_to(url)
    }

    /// Open `url` in the browser pages.
    pub(super) fn browse_to(&mut self, url: String) -> Vec<Effect> {
        let Some(whole) = address(&url) else { return Vec::new() };
        self.state.browser.url = whole.clone();
        self.state.browser.opening = true;
        self.refresh();
        vec![Effect::Browse(whole)]
    }

    /// The page the runtime read at `url`, or why it could not be.
    pub fn browsed(&mut self, url: String, page: Result<Page, String>) {
        let browser = &mut self.state.browser;
        browser.url = url.clone();
        browser.page = Some(page);
        browser.opening = false;
        if !browser.history.iter().any(|h| h == &url) {
            browser.history.push(url);
        }
        self.refresh();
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
pub const BROWSE_READING: Text = own("正文", "正文", "The page");
pub const BROWSE_OPEN_READER: Text = own("在阅读页看全文和链接", "在閱讀頁看全文和連結", "Read it all, and its links");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;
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
        assert_eq!(tap(&mut app, &f, &i, Action::BrowseStart), vec![Effect::Browse("http://example.com".into())]);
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

    #[test]
    fn a_page_that_could_not_be_read_says_why() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::BrowserReader, W, H, PPD);
        app.browsed("http://example.com".into(), Err("the server answered 404".into()));
        assert_eq!(app.state.browser.failed(), Some("the server answered 404"));
        app.frame(&f, &i);
    }
}
