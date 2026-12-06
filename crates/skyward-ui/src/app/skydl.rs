//! The download page: the files taken from addresses on the network, in
//! pieces at once, kept as a list of tasks to start, stop and take away.

use super::*;
use crate::app::own;

/// How many pieces a download is taken in at once, as the page offers them.
pub const PIECES: [u64; 5] = [1, 4, 8, 12, 16];

/// How many downloads are taken at once; the rest wait their turn.
pub const DL_AT_ONCE: usize = 3;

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

/// The address a typed line asks for: what has a scheme of its own is left
/// as typed, and a bare name or address is read as http, as a browser reads
/// it. Empty for nothing typed.
pub fn address_of(typed: &str) -> Option<String> {
    let url = typed.trim();
    match url.is_empty() {
        true => None,
        false if url.contains("://") => Some(url.to_string()),
        false => Some(format!("http://{url}")),
    }
}

/// One file being taken from an address, as the page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DlTask {
    pub id: u64,
    /// The address, as it was asked for.
    pub url: String,
    /// The name it is saved under.
    pub name: String,
    /// How many pieces it is taken in at once.
    pub pieces: u64,
    /// None until the download has begun.
    pub progress: Option<SkyProgress>,
    /// Bytes a second.
    pub rate: u64,
    pub end: Option<SkyDlEnd>,
    /// Stopping was asked for and is under way.
    pub stopping: bool,
    /// A worker is on it now.
    pub running: bool,
}

impl DlTask {
    /// Whether it has ended, well or not.
    pub fn over(&self) -> bool {
        self.end.is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkyDlEnd {
    Done,
    Stopped,
    Failed(Failure),
}

/// How the pieces taken one at a time stand, as the download tells it.
pub use skyward_net::segments::Progress as SkyProgress;

/// The downloads added, in the order they were added: the files taken from
/// addresses, and where they go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dl {
    pub tasks: Vec<DlTask>,
    /// The id the next task added takes.
    pub next: u64,
    /// The folder under internal storage the files go into; empty for
    /// [`SKYDL_FOLDER`].
    pub folder: String,
    /// Which of [`PIECES`] new downloads are taken in at once.
    pub pieces: usize,
}

impl Default for Dl {
    fn default() -> Self {
        Dl { tasks: Vec::new(), next: 1, folder: String::new(), pieces: 1 }
    }
}

pub const SKYDL_ADDRESS: Text = own("下载地址", "下載位址", "Address");
pub const SKYDL_PIECES: Text = own("同时分段", "同時分段", "Pieces at once");
pub const SKYDL_PIECE_ONE: Text = own("段", "段", "pieces");
pub const SKYDL_SAVE_TO: Text = own("保存到", "儲存到", "Save to");
pub const SKYDL_ADD: Text = own("添加下载", "新增下載", "Add download");
pub const SKYDL_TASKS: Text = own("下载任务", "下載任務", "Downloads");
pub const SKYDL_EMPTY: Text = own("还没有下载任务：在上面输入地址，点「添加下载」，最多同时下三份。", "還沒有下載任務：在上面輸入位址，點「新增下載」，最多同時下三份。", "No downloads yet: type an address above and add it; three go at once at most.");
pub const SKYDL_STOP: Text = own("停止", "停止", "Stop");
pub const SKYDL_STOPPING: Text = own("正在停止", "正在停止", "Stopping");
pub const SKYDL_AGAIN: Text = own("继续", "繼續", "Go on");
pub const SKYDL_RETRY: Text = own("重试", "重試", "Try again");
pub const SKYDL_REMOVE: Text = own("移除", "移除", "Remove");
pub const SKYDL_QUEUED: Text = own("排队中", "排隊中", "Waiting its turn");
pub const SKYDL_DONE: Text = own("已下载完。", "已下載完。", "The whole file is in.");
pub const SKYDL_STOPPED: Text = own("已停止，已取到的部分留着，再下会接着取。", "已停止，已取到的部分留著，再下會接著取。", "Stopped. What came is kept, and goes on from there.");
pub const SKYDL_GETTING: Text = own("正在连接…", "正在連線…", "Connecting…");
pub const SKYDL_HINT: Text = own("文件名取自地址的最后一段，裸地址按 http 取；服务器不支持分段、或文件不到 4 MiB 时，自动退回单连接，断了也接着取。", "檔名取自位址的最後一段，裸位址按 http 取；伺服器不支援分段、或檔案不到 4 MiB 時，自動退回單一連線，斷了也接著取。", "The name comes from the last part of the address, a bare one read as http. A server that takes no ranges, or a file under 4 MiB, falls back to one connection, which carries on where it stopped.");
pub const SKYDL_NEED_ADDRESS: Text = own("先输入下载地址", "先輸入下載位址", "Type the address first");

impl Dl {
    /// The folder the files go into, under internal storage.
    pub fn folder(&self) -> &str {
        match self.folder.trim_end_matches('/') {
            "" => SKYDL_FOLDER,
            folder => folder,
        }
    }

    /// How many downloads are being taken now.
    pub fn running(&self) -> usize {
        self.tasks.iter().filter(|t| t.running && !t.over()).count()
    }

    /// The task at `i`, if there is one.
    pub fn task(&self, i: usize) -> Option<&DlTask> {
        self.tasks.get(i)
    }
}

impl App {
    /// A download moved on: how far it has come, and how fast it goes, in
    /// bytes a second.
    pub fn dl_progress(&mut self, id: u64, progress: SkyProgress, rate: u64) {
        let Some(task) = self.state.dl.tasks.iter_mut().find(|t| t.id == id) else { return };
        task.progress = Some(progress);
        task.rate = rate;
        if self.screen() == Screen::SkyDownload {
            self.refresh();
        }
    }

    /// A download ended, as `end` says: the next waiting one goes on with
    /// it.
    pub fn dl_ended(&mut self, id: u64, end: SkyDlEnd, now: u64) -> Vec<Effect> {
        let Some(task) = self.state.dl.tasks.iter_mut().find(|t| t.id == id) else { return Vec::new() };
        task.running = false;
        task.stopping = false;
        task.end = Some(end);
        self.wake(now);
        self.refresh();
        self.dl_pump()
    }

    /// Start the downloads waiting their turn, as many as go at once.
    pub fn dl_pump(&mut self) -> Vec<Effect> {
        let mut fx = Vec::new();
        let folder = self.state.dl.folder().to_string();
        while self.state.dl.running() < DL_AT_ONCE {
            let Some(task) = self.state.dl.tasks.iter_mut().find(|t| !t.running && !t.over()) else {
                break;
            };
            task.running = true;
            task.end = None;
            task.stopping = false;
            let path = format!("{folder}/{}", task.name);
            fx.push(Effect::DlStart { id: task.id, url: task.url.clone(), path, pieces: task.pieces });
        }
        fx
    }

    /// Add the address typed to the downloads, and start it if it can.
    pub fn dl_add(&mut self, now: u64) -> Vec<Effect> {
        let l = self.state.lang;
        let Some(url) = address_of(&self.state.sky_url) else {
            self.say(l.pick(SKYDL_NEED_ADDRESS), now);
            return Vec::new();
        };
        if !self.state.data.storage_open() {
            self.open(Screen::Decrypt);
            return self.arrive_at(Screen::Decrypt);
        }
        self.state.sky_url.clear();
        // The address is added from its own page; the list shows the task.
        if self.screen() == Screen::DlAdd {
            self.open(Screen::SkyDownload);
        }
        let name = name_of(&url);
        self.dl_push(url, name)
    }

    /// Put `url` among the downloads under `name` and start it if it can:
    /// where a browser page hands over what it saves.
    pub fn dl_push(&mut self, url: String, name: String) -> Vec<Effect> {
        if !self.state.data.storage_open() {
            self.open(Screen::Decrypt);
            return self.arrive_at(Screen::Decrypt);
        }
        let id = self.state.dl.next;
        let pieces = PIECES[self.state.dl.pieces.min(PIECES.len() - 1)];
        self.state.dl.next += 1;
        self.state.dl.tasks.push(DlTask {
            id,
            url,
            name,
            pieces,
            progress: None,
            rate: 0,
            end: None,
            stopping: false,
            running: false,
        });
        self.refresh();
        self.dl_pump()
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
    fn an_address_without_a_scheme_is_read_as_http() {
        assert_eq!(address_of("a.example.com/rom.zip").as_deref(), Some("http://a.example.com/rom.zip"));
        assert_eq!(address_of("  https://a.example.com/x  ").as_deref(), Some("https://a.example.com/x"));
        assert_eq!(address_of("ftp://a.example.com/x").as_deref(), Some("ftp://a.example.com/x"), "any scheme is taken as typed");
        assert_eq!(address_of("   "), None);
    }

    #[test]
    fn the_download_page_keeps_what_is_added_and_takes_three_at_once() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::DlAdd, W, H, PPD);
        app.state.data = Data::Open;
        assert!(tap(&mut app, &f, &i, Action::DlAdd).is_empty(), "no address, nothing to add");
        assert_eq!(toast(&app), Some("先输入下载地址"));
        assert_eq!(app.screen(), Screen::DlAdd, "nothing typed, the page stays");
        app.state.sky_url = "a.example.com/rom.zip".into();
        assert_eq!(
            tap(&mut app, &f, &i, Action::DlAdd),
            vec![Effect::DlStart {
                id: 1,
                url: "http://a.example.com/rom.zip".into(),
                path: "Download/rom.zip".into(),
                pieces: 4
            }]
        );
        assert_eq!(app.screen(), Screen::SkyDownload, "the list shows the task added");
        assert_eq!(app.state.dl.tasks.len(), 1);
        assert_eq!(app.state.sky_url, "", "the address is taken up by the task");
        for name in ["b.zip", "c.zip", "d.zip"] {
            app.open(Screen::DlAdd);
            app.refresh();
            app.state.sky_url = format!("a.example.com/{name}");
            tap(&mut app, &f, &i, Action::DlAdd);
        }
        assert_eq!(app.state.dl.tasks.len(), 4);
        assert_eq!(app.state.dl.running(), DL_AT_ONCE, "three go at once");
        let second = app.state.dl.tasks[1].id;
        assert_eq!(tap(&mut app, &f, &i, Action::DlToggle(1)), vec![Effect::DlStop(second)]);
        assert!(app.state.dl.tasks[1].stopping);
        // The first one ends: the one that waited its turn goes on.
        let waiting = app.state.dl.tasks[3].id;
        assert_eq!(app.dl_ended(1, SkyDlEnd::Done, 5_000).len(), 1, "the one that waited starts");
        assert_eq!(app.state.dl.tasks[0].end, Some(SkyDlEnd::Done));
        assert!(app.state.dl.tasks[3].running, "and the last is on its way");
        assert_eq!(app.state.dl.tasks[3].id, waiting);
    }

    #[test]
    fn a_download_needs_the_data_partition_open_to_be_saved_into() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::DlAdd, W, H, PPD);
        app.state.sky_url = "https://a.example.com/rom.zip".into();
        app.state.data = Data::Closed;
        app.refresh();
        tap(&mut app, &f, &i, Action::DlAdd);
        assert_eq!(app.screen(), Screen::Decrypt, "the files go into internal storage, which opens first");
        assert!(app.state.dl.tasks.is_empty());
    }
}
