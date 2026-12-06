//! The download page: a file taken from an address on the network, in
//! pieces at once.

use super::*;
use crate::app::own;

/// How many pieces a download is taken in at once, as the page offers them.
pub const PIECES: [u64; 5] = [1, 4, 8, 12, 16];

/// The folder under internal storage the files taken go to, from its top.
pub const SKYDL_FOLDER: &str = "Download";

/// The name a file from `url` is saved as: the last part of its path, cut
/// of what asks for a range or says where it came from.
pub fn name_of(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let last = path.rsplit('/').next().unwrap_or("");
    let cleaned: String = last.chars().filter(|c| !matches!(c, '/' | '\\' | '\0')).take(96).collect();
    match cleaned.as_str() {
        "" | "." | ".." => "download.bin".to_string(),
        _ => cleaned,
    }
}

/// Taking a file from an address, as the page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkyDl {
    /// The address, as it was asked for.
    pub url: String,
    /// The name it is saved under.
    pub name: String,
    /// None until the download has begun.
    pub progress: Option<SkyProgress>,
    /// Bytes a second.
    pub rate: u64,
    pub outcome: Option<SkyDlEnd>,
    /// Stopping was asked for and is under way.
    pub stopping: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkyDlEnd {
    Done,
    Stopped,
    Failed(Failure),
}

/// How the pieces taken one at a time stand, as the download tells it.
pub use skyward_net::segments::Progress as SkyProgress;

pub const SKYDL_ADDRESS: Text = own("下载地址", "下載位址", "Address");
pub const SKYDL_PIECES: Text = own("同时分段", "同時分段", "Pieces at once");
pub const SKYDL_PIECE_ONE: Text = own("段", "段", "pieces");
pub const SKYDL_SAVE_TO: Text = own("保存到", "儲存到", "Save to");
pub const SKYDL_START: Text = own("开始下载", "開始下載", "Download");
pub const SKYDL_STOP: Text = own("停止下载", "停止下載", "Stop");
pub const SKYDL_STOPPING: Text = own("正在停止", "正在停止", "Stopping");
pub const SKYDL_AGAIN: Text = own("重新下载", "重新下載", "Download again");
pub const SKYDL_RESET: Text = own("换个地址", "換個位址", "Another address");
pub const SKYDL_DONE: Text = own("整份文件已下载完。", "整份檔案已下載完。", "The whole file is in.");
pub const SKYDL_STOPPED: Text = own("已停止，已取到的部分留着，再下会接着取。", "已停止，已取到的部分留著，再下會接著取。", "Stopped. What came is kept, and goes on from there.");
pub const SKYDL_GETTING: Text = own("正在连接…", "正在連線…", "Connecting…");
pub const SKYDL_HINT: Text = own("文件名取自地址的最后一段；服务器不支持分段、或文件不到 4 MiB 时，自动退回单连接，断了也接着取。", "檔名取自位址的最後一段；伺服器不支援分段、或檔案不到 4 MiB 時，自動退回單一連線，斷了也接著取。", "The name comes from the last part of the address. A server that takes no ranges, or a file under 4 MiB, falls back to one connection, which carries on where it stopped.");
pub const SKYDL_NEED_ADDRESS: Text = own("先输入下载地址", "先輸入下載位址", "Type the address first");
pub const SKYDL_BAD_ADDRESS: Text = own("地址要以 http:// 或 https:// 开头", "位址要以 http:// 或 https:// 開頭", "The address starts with http:// or https://");
pub const SKYDL_ALREADY: Text = own("已经有一个下载在进行了", "已經有一個下載在進行了", "A download is under way already");

impl State {
    /// Whether a file is being taken from an address.
    pub fn sky_downloading(&self) -> bool {
        self.sky_dl.as_ref().is_some_and(|d| d.outcome.is_none())
    }
}

impl App {
    /// How far taking a file has come, and how fast it goes, in bytes a
    /// second.
    pub fn sky_dl_progress(&mut self, progress: SkyProgress, rate: u64) {
        let job = self.state.sky_dl.as_mut().expect("only a download under way moves on");
        job.progress = Some(progress);
        job.rate = rate;
        if self.screen() == Screen::SkyDownload {
            self.refresh();
        }
    }

    /// Taking a file has ended, as `end` says: the page shows how.
    pub fn sky_dl_ended(&mut self, end: SkyDlEnd, now: u64) {
        let job = self.state.sky_dl.as_mut().expect("only a download under way ends");
        job.stopping = false;
        job.outcome = Some(end);
        self.wake(now);
        self.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;

    #[test]
    fn a_name_comes_from_the_last_part_of_the_address() {
        assert_eq!(name_of("https://a.example.com/rom/lineage-22.zip"), "lineage-22.zip");
        assert_eq!(name_of("https://a.example.com/get?id=7&name=x.zip"), "get", "what asks comes off");
        assert_eq!(name_of("https://a.example.com/dir/"), "download.bin", "a folder names nothing");
        assert_eq!(name_of("https://a.example.com/..%2Fevil"), "..%2Fevil", "no separator gets through");
    }

    #[test]
    fn the_download_page_takes_the_address_typed_into_pieces_into_storage() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Toolbox, W, H, PPD);
        app.state.data = Data::Open;
        tap(&mut app, &f, &i, Action::Open(Screen::SkyDownload));
        assert_eq!(app.screen(), Screen::SkyDownload);
        assert!(tap(&mut app, &f, &i, Action::SkyStart).is_empty(), "no address, nothing to take");
        assert_eq!(toast(&app), Some("先输入下载地址"));
        app.state.sky_url = "ftp://a.example.com/x.zip".into();
        app.refresh();
        assert!(tap(&mut app, &f, &i, Action::SkyStart).is_empty());
        assert_eq!(toast(&app), Some("地址要以 http:// 或 https:// 开头"));
        app.state.sky_url = "https://a.example.com/roms/rom.zip".into();
        app.refresh();
        tap(&mut app, &f, &i, Action::SkyPiecesNext);
        assert_eq!(PIECES[app.state.sky_pieces], 12, "the pieces offered go on to the next");
        assert_eq!(
            tap(&mut app, &f, &i, Action::SkyStart),
            vec![Effect::SkyDownload {
                url: "https://a.example.com/roms/rom.zip".into(),
                path: "Download/rom.zip".into(),
                pieces: 12
            }]
        );
        assert!(app.state.sky_downloading());
        app.sky_dl_progress(SkyProgress::Downloading { done: 1 << 20, total: 4 << 20 }, 2 << 20);
        assert_eq!(tap(&mut app, &f, &i, Action::SkyStop), vec![Effect::StopSkyDownload]);
        assert!(!app.frame(&f, &i).hits.iter().any(|h| h.action == Action::SkyStop), "stopping, it is not asked again");
        // A panel just woken keeps the next finger from pressing
        // anything, so the download ends a moment later.
        let later = 5_000;
        app.sky_dl_ended(SkyDlEnd::Stopped, later);
        assert!(!app.state.sky_downloading());
        assert!(app.frame(&f, &i).hits.iter().any(|h| h.action == Action::SkyStart), "a stopped download is offered again");
        tap_at(&mut app, &f, &i, Action::SkyReset, later + 1_000);
        assert!(app.state.sky_dl.is_none(), "the address comes back to be typed again");
    }

    #[test]
    fn a_download_needs_the_data_partition_open_to_be_saved_into() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::SkyDownload, W, H, PPD);
        app.state.sky_url = "https://a.example.com/rom.zip".into();
        app.state.data = Data::Closed;
        app.refresh();
        tap(&mut app, &f, &i, Action::SkyStart);
        assert_eq!(app.screen(), Screen::Decrypt, "the files go into internal storage, which opens first");
        assert!(!app.state.sky_downloading());
    }
}
