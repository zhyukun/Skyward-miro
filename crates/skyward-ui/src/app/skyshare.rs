//! Sharing files over a browser with the phones and computers around: the
//! recovery serves a page, and anything with a browser sends and takes
//! files without installing anything.

use super::*;
use crate::app::own;

/// The folder under internal storage the shared files sit in, from its top.
pub const SHARE_FOLDER: &str = "SkySend";

/// The port the page is served on.
pub const SHARE_PORT: u16 = 8080;

/// What the page says when files are not being shared yet, whatever the
/// network is doing.
pub const SHARE_OFF: Text = own("未启动互传", "未啟動互傳", "Not sharing yet");

/// The bar that takes the folder the file page shows.
pub const FOLDER_USE: Text = own("用这个文件夹", "用這個資料夾", "Use this folder");

/// The row to the WLAN settings, shown whether or not a network is joined.
pub const WLAN_SETTINGS: Text = own("WLAN 设置", "WLAN 設定", "WLAN settings");

/// The title of the file page while the folder to share from is named.
pub const PICK_FOLDER: Text = own("选择保存位置", "選擇儲存位置", "Choose the folder");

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

pub const SHARE_HEADING: Text = own("浏览器互传", "瀏覽器互傳", "Over a browser");
pub const SHARE_ADDRESS: Text = own("在电脑的浏览器里打开", "在電腦的瀏覽器裡開啟", "Open this in a browser");
pub const SHARE_SAVE_TO: Text = own("保存到", "儲存到", "Save to");
pub const SHARE_START: Text = own("开始互传", "開始互傳", "Share files");
pub const SHARE_STOP: Text = own("停止互传", "停止互傳", "Stop sharing");
pub const SHARE_JOIN_WLAN: Text = own("先去连上 Wi-Fi", "先去連上 Wi-Fi", "Join a Wi-Fi network");
pub const SHARE_OFF_NETWORK: Text = own("这台设备还没有连上网络", "這台裝置還沒有連上網路", "Not on a network yet");
pub const SHARE_HINT: Text = own("同一个 Wi-Fi 下的手机和电脑都能打开这个地址：可以直接下载里面的文件，也可以上传文件进来，对方什么都不用装。", "同一個 Wi-Fi 下的手機和電腦都能開啟這個位址：可以直接下載裡面的檔案，也可以上傳檔案進來，對方什麼都不用裝。", "Any phone or computer on the same Wi-Fi can open this address, take the files in it, and give files to it. Nothing is installed on their side.");
pub const SHARE_ON_HINT: Text = own("现在可以互传了：在电脑的浏览器里打开上面的地址即可。停止互传后地址就不再应答。", "現在可以互傳了：在電腦的瀏覽器裡開啟上面的位址即可。停止互傳後位址就不再應答。", "Sharing now: open the address above in a browser on the computer. Once sharing is stopped it answers no more.");
pub const SHARE_NEED_NETWORK: Text = own("先把这台设备连上 Wi-Fi，电脑才找得到它。", "先把這台裝置連上 Wi-Fi，電腦才找得到它。", "Join a Wi-Fi network first, so the computer can find this device.");
pub const SHARE_FAILED: Text = own("没能打开互传页面，8080 端口可能被占用了", "沒能開啟互傳頁面，8080 埠可能被佔用了", "The page did not open; port 8080 may be taken");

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
    fn without_a_network_starting_it_says_to_join_one_first() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::SkySend, W, H, PPD);
        app.state.data = Data::Open;
        assert!(!app.state.share_online());
        assert_eq!(tap(&mut app, &f, &i, Action::ShareStart), Vec::new(), "nothing is shared over a network that is not joined");
        assert!(
            app.frame(&f, &i).hits.iter().any(|h| h.action == Action::Open(Screen::Wlan)),
            "the WLAN settings are a tap away whether or not one is joined"
        );
    }

    #[test]
    fn the_folder_shared_from_is_picked_in_the_file_manager() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::SkySend, W, H, PPD);
        app.state.data = Data::Open;
        tap(&mut app, &f, &i, Action::PickShareFolder);
        assert_eq!(app.screen(), Screen::Files, "the folder is chosen in the file manager");
        assert_eq!(app.state.picking, Some(Picked::Share));
        app.state.files = Folder::new("/storage/emulated/0/Download");
        let frame = app.frame(&f, &i);
        let dock = frame.dock.as_ref().expect("the bar to take the folder is held at the bottom");
        assert!(dock.hits.iter().any(|h| h.action == Action::TakeFolder));
        tap(&mut app, &f, &i, Action::TakeFolder);
        assert_eq!(app.screen(), Screen::SkySend);
        assert_eq!(app.state.share_folder, "/storage/emulated/0/Download");
        assert_eq!(app.state.picking, None);
    }
}
