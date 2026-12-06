//! Sharing files over a browser with the phones and computers around: the
//! recovery serves a page, and anything with a browser sends and takes
//! files without installing anything.

use super::*;

/// The folder under internal storage the shared files sit in, from its top.
pub const SHARE_FOLDER: &str = "SkySend";

/// The port the page is served on.
pub const SHARE_PORT: u16 = 8080;

/// Files shared over a browser, as the page shows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkyShare {
    /// The port the page is served on.
    pub port: u16,
}

impl State {
    /// The address of the network joined, where the page could be opened
    /// from another device.
    pub fn network_at(&self) -> Option<String> {
        let joined = self.wlan.as_ref()?.joined.as_ref()?;
        match &joined.stage {
            Joining::Connected(link) => Some(link.address.to_string()),
            _ => None,
        }
    }

    /// Whether a device beside this one could open the page.
    pub fn share_online(&self) -> bool {
        self.network_at().is_some()
    }

    /// The address the page is at, where it is served and the network
    /// joined tells where.
    pub fn share_at(&self) -> Option<String> {
        let share = self.share.as_ref()?;
        self.network_at().map(|at| format!("http://{at}:{}", share.port))
    }
}

impl App {
    /// The page is served on `port`: the address shows, and the folder the
    /// files go into.
    pub fn share_opened(&mut self, port: u16) {
        self.state.share = Some(SkyShare { port });
        self.refresh();
    }

    /// The page could not be served: `why`, and it is not on.
    pub fn share_failed(&mut self, why: &str, now: u64) {
        self.state.share = None;
        self.say(why, now);
        self.refresh();
    }

    /// Serving was stopped, or did not begin.
    pub fn share_stopped(&mut self) {
        self.state.share = None;
        self.refresh();
    }
}

pub const SHARE_HEADING: Text = ["浏览器互传", "瀏覽器互傳", "Over a browser"];
pub const SHARE_ADDRESS: Text = ["在电脑的浏览器里打开", "在電腦的瀏覽器裡開啟", "Open this in a browser"];
pub const SHARE_SAVE_TO: Text = ["保存到", "儲存到", "Save to"];
pub const SHARE_START: Text = ["开始互传", "開始互傳", "Share files"];
pub const SHARE_STOP: Text = ["停止互传", "停止互傳", "Stop sharing"];
pub const SHARE_JOIN_WLAN: Text = ["先去连上 Wi-Fi", "先去連上 Wi-Fi", "Join a Wi-Fi network"];
pub const SHARE_OFF_NETWORK: Text = ["这台设备还没有连上网络", "這台裝置還沒有連上網路", "Not on a network yet"];
pub const SHARE_HINT: Text = [
    "同一个 Wi-Fi 下的手机和电脑都能打开这个地址：可以直接下载里面的文件，也可以上传文件进来，对方什么都不用装。",
    "同一個 Wi-Fi 下的手機和電腦都能開啟這個位址：可以直接下載裡面的檔案，也可以上傳檔案進來，對方什麼都不用裝。",
    "Any phone or computer on the same Wi-Fi can open this address, take the files in it, and give files to it. Nothing is installed on their side.",
];
pub const SHARE_ON_HINT: Text = [
    "现在可以互传了：在电脑的浏览器里打开上面的地址即可。停止互传后地址就不再应答。",
    "現在可以互傳了：在電腦的瀏覽器裡開啟上面的位址即可。停止互傳後位址就不再應答。",
    "Sharing now: open the address above in a browser on the computer. Once sharing is stopped it answers no more.",
];
pub const SHARE_NEED_NETWORK: Text = [
    "先把这台设备连上 Wi-Fi，电脑才找得到它。",
    "先把這台裝置連上 Wi-Fi，電腦才找得到它。",
    "Join a Wi-Fi network first, so the computer can find this device.",
];
pub const SHARE_FAILED: Text = [
    "没能打开互传页面，8080 端口可能被占用了",
    "沒能開啟互傳頁面，8080 埠可能被佔用了",
    "The page did not open; port 8080 may be taken",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;

    #[test]
    fn sharing_needs_a_network_and_internal_storage() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::SkySend, W, H, PPD);
        app.state.data = Data::Closed;
        app.state.wlan = Some(connected("Skyward"));
        app.refresh();
        assert!(app.state.share_online());
        tap(&mut app, &f, &i, Action::ShareStart);
        assert_eq!(app.screen(), Screen::Decrypt, "the files are served from internal storage, which opens first");
        app.state.data = Data::Open;
        app.open(Screen::SkySend);
        app.refresh();
        assert_eq!(tap(&mut app, &f, &i, Action::ShareStart), vec![Effect::ShareStart]);
        app.share_opened(8080);
        assert_eq!(app.state.share_at().as_deref(), Some("http://192.168.1.23:8080"));
        assert!(app.frame(&f, &i).hits.iter().any(|h| h.action == Action::ShareStop));
        assert_eq!(tap(&mut app, &f, &i, Action::ShareStop), vec![Effect::ShareStop]);
        assert!(app.state.share_at().is_none(), "the address answers no more");
    }

    #[test]
    fn without_a_network_the_page_offers_to_join_one_first() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::SkySend, W, H, PPD);
        app.state.data = Data::Open;
        assert!(!app.state.share_online());
        assert!(
            !app.frame(&f, &i).hits.iter().any(|h| h.action == Action::ShareStart),
            "nothing is shared over a network that is not joined"
        );
        assert!(app.frame(&f, &i).hits.iter().any(|h| h.action == Action::Open(Screen::Wlan)));
    }
}
