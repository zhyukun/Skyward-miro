//! What the pages show and the user changes, all in one place.

use super::*;

/// What the file page is open to name, when it is: the folder files are
/// shared from, or the folder downloads are saved into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    Share,
    Download,
}

/// How a folder's entries are ordered: by name, largest first, or newest
/// first, folders before files whichever it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Name,
    Size,
    Time,
}

impl Sort {
    /// The order the button that turns it goes to next.
    pub fn next(self) -> Sort {
        match self {
            Sort::Name => Sort::Size,
            Sort::Size => Sort::Time,
            Sort::Time => Sort::Name,
        }
    }
}

/// The twin file manager's two panes: a folder of its own for each, and
/// which of them the next folder read is of.
#[derive(Clone, Debug, PartialEq)]
pub struct Twin {
    pub folders: [Folder; 2],
    pub side: usize,
    /// The order both panes show, which the path bar's button turns.
    pub sort: Sort,
}

impl Default for Twin {
    fn default() -> Twin {
        Twin { folders: [Folder::new("/"), Folder::new("/")], side: 0, sort: Sort::Name }
    }
}

/// The address bar as the look page leaves it: how round it is, how solid,
/// how thick its edge, how far it stands from the sides, and how large the
/// address is set. Each is a share of its own span.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub round: f32,
    pub solid: f32,
    pub edge: f32,
    pub wide: f32,
    pub face: f32,
}

impl Look {
    /// Where the bar stands before the look page is touched: a solid pill
    /// with no edge to it, ten dp off the sides.
    pub const fn new() -> Self {
        Self { round: 1.0, solid: 1.0, edge: 0.0, wide: 0.5, face: 0.0 }
    }
}

/// Choices the pages show and the user changes, and where installing
/// stands.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// The language the pages speak.
    pub lang: Lang,
    /// What the recovery keeps to paste: the address of a page copied, or
    /// the path of an entry copied, in the file of its own on /metadata.
    pub clipboard: String,
    /// Which of the browser's three lists shows: the bookmarks, the pages
    /// read before, and the downloads.
    pub lists: usize,
    /// Which page of the browser's menu shows.
    pub menu_page: usize,
    /// Which identity the browser wears when it asks a site for a page.
    pub identity: usize,
    /// 隐身: the pages read go no further than the screen, and none of
    /// them is kept as history.
    pub private: bool,
    /// What the clear-data page has ticked: the history, the bookmarks,
    /// the downloads list, and the clipboard.
    pub clear: [bool; 4],
    /// How round the browser's address bar is: the pill, a rounded box, a
    /// square one.
    /// The row of the browser's settings whose choices are open, if any.
    pub set_choice: Option<usize>,
    /// Where words typed in the bar are looked up: a place in [`ENGINES`].
    pub engine: usize,
    /// The look page's five shares of their spans.
    pub look: Look,
    /// The link held long, whose sheet is up: a place in the page's links.
    pub link_menu: Option<usize>,
    /// The language was chosen on the language page, now or at an earlier
    /// start, where otherwise it is the one the system names.
    pub language_chosen: bool,
    pub dark: bool,
    pub brightness: f32,
    /// How long the screen stays on with nothing touched, by its place in
    /// [`SCREEN_OFF`].
    pub screen_off: usize,
    /// The clock and the times on the pages keep the time zone the
    /// installed system is set to, where that is known.
    pub follow_system_zone: bool,
    /// The time zone chosen on its pages, by its place in [`TIME_ZONES`],
    /// which the clock keeps while the system's is not followed or not
    /// known.
    pub time_zone: usize,
    /// The time zone the installed system is set to, as far as it is
    /// known: read from the data partition once it opens, and until then
    /// the one read at an earlier start, or the one the system is built to
    /// start in.
    pub system_zone: Option<SystemZone>,
    /// The time, in Unix seconds and to the minute, at which the time zone
    /// pages tell how far each zone is from UTC.
    pub now: i64,
    pub vibrate: bool,
    /// How strongly the motor taps, from 0 at the slider's left end to 1
    /// at its right.
    pub vibration: f32,
    /// A computer connected over USB is offered internal storage.
    pub file_transfer: bool,
    /// The disks the mass storage page can hand to a computer, which of them
    /// is ticked, and the ones handed over until they are taken back.
    pub mass: Mass,
    pub reboot: usize,
    /// What the wipe page has chosen, by place in [`WIPES`].
    pub wipe: [bool; WIPES.len()],
    /// The phone has a cache partition, which the wipe page then offers.
    pub cache_partition: bool,
    /// How many folders of its own the phone keeps logs in on the data
    /// partition, which erasing the logs takes in.
    pub phone_logs: usize,
    pub pattern: Vec<usize>,
    /// How far the swipe-to-confirm knob is dragged, 0 to 1.
    pub confirm: f32,
    pub install: Install,
    /// Where the package being installed comes from.
    pub source: Source,
    /// The name of the file being installed, when it is one on the phone.
    pub package_name: Option<String>,
    /// What the install script last run showed, its latest lines.
    pub script_output: Vec<String>,
    /// A zip's install script runs only if the zip was signed with one of
    /// the phone's update keys.
    pub check_signature: bool,
    /// The phone keeps its recovery in a partition of each slot, which the
    /// install page then offers to keep Skyward in.
    pub recovery_partitions: bool,
    /// Skyward goes back into the recovery partitions an install writes
    /// over.
    pub keep_recovery: bool,
    /// How Skyward went back into the recovery partitions the install
    /// wrote over, where it did.
    pub reflash: Option<Reflash>,
    /// The mount page's partitions, as the runtime last read them, or why
    /// it could not.
    pub mounts: Result<Vec<MountRow>, String>,
    pub mount_failure: Option<MountFailure>,
    /// Which of [`BACKUP_PARTS`] a backup takes.
    pub backup: [bool; 5],
    /// Where a backup goes.
    pub backup_to: Place,
    pub compress: bool,
    pub verify: bool,
    /// The backups found, newest first, those that cannot be read last.
    pub backups: Vec<BackupEntry>,
    /// The backup the restore page shows, as it was found, and which of its
    /// parts to restore.
    pub restore: Option<(BackupEntry, [bool; 5])>,
    /// Backing up or restoring under way, or how it last ended.
    pub backup_job: Option<BackupJob>,
    /// Which logs to export: the recovery's, the kernel's.
    pub logs: [bool; 2],
    /// Where the logs go: 0 for the temporary folder, 1 for internal
    /// storage.
    pub logs_to: usize,
    /// What the phone's boot control holds of the slots, as the runtime
    /// last read it for the slot or reboot page, or why it could not.
    pub boot_slots: Option<Result<BootSlots, String>>,
    /// The slot picked on the slot page to start next; with none picked,
    /// the page shows the one the boot control starts next.
    pub next_slot: Option<Slot>,
    /// The phone has what a second system needs: boot and init_boot
    /// partitions in both slots, which a switch writes, and recovery
    /// partitions apart from them, which keep Skyward through it.
    pub dual_boot: bool,
    /// The systems, as the runtime last read them, or why it could not;
    /// none until it has.
    pub systems: Option<Result<Overview, String>>,
    /// The system picked on the systems page to start next; with none
    /// picked, the page shows the one that starts.
    pub system_pick: Option<Who>,
    /// Work on the systems under way.
    pub systems_work: Option<SystemsWork>,
    /// Why the second system's start stopped, as its first program told
    /// it, which the systems page shows.
    pub system_notice: Option<String>,
    /// Where the data partition stands, and what is typed at the screen
    /// lock its users' own files wait on.
    pub data: Data,
    pub code: String,
    /// What is typed in the search field.
    pub search: String,
    /// The on-screen keyboard's layer.
    pub layer: Layer,
    /// The key of the on-screen keyboard, or the choice of a list open over
    /// the page, a finger holds down.
    pub held: Option<Action>,
    /// The folder the file manager shows.
    pub files: Folder,
    /// The two folders the twin file manager shows.
    pub twin: Twin,
    /// What is picked in each pane of the twin file manager, by name, and
    /// whether the pane picks at all.
    pub twin_sel: [Vec<String>; 2],
    pub twin_picking: [bool; 2],
    /// What the file page is open to name, if it is: the bar at the bottom
    /// takes the folder shown for it.
    pub picking: Option<Picked>,
    /// The folder files are shared from; empty for the one the runtime makes
    /// by default.
    pub share_folder: String,
    /// How far each pane of the twin file manager is scrolled, in pixels:
    /// the folders on the left, the files on the right.
    pub twin_scroll: [f32; 2],
    /// The file manager's own choices, kept in the settings file: how large
    /// the rows are (0 small, 1 as drawn, 2 large), how many lines a name
    /// takes, the day's form (0 short, 1 to the second), whether the
    /// one-column list shows permissions and size, whether a delete bins an
    /// entry and how long a binned one stays, and where the two panes start.
    pub list_size: usize,
    pub list_lines: usize,
    pub stamp: usize,
    pub show_perms: bool,
    pub trash: bool,
    pub trash_default: bool,
    pub trash_days: u32,
    pub twin_left: String,
    pub twin_right: String,
    /// The pages the browser pages read.
    pub browser: Browser,
    /// The folder of internal storage the saved pages are listed from, its
    /// full path.
    pub offline_folder: String,
    /// The pages saved there, newest first, as last listed.
    pub offline: Vec<FileRow>,
    /// The sites treated in ways of their own, in the order their pages were
    /// added.
    pub sites: Vec<Site>,
    /// Whether links to ad and counting hosts are taken out of a page.
    pub adblock: bool,
    /// The hosts let through the blocker.
    pub ads_ok: Vec<String>,
    /// How many links have been taken out since the count was cleared.
    pub blocked: u64,
    /// How many the page read last had taken out of it.
    pub blocked_here: usize,
    /// Why there are none, where the folder could not be read.
    pub offline_why: Option<String>,
    /// The folder of internal storage a file to install is chosen in, its
    /// path from the top of the storage.
    pub storage: Folder,
    /// The USB drive plugged in, as the runtime last found it, and the
    /// folder of it a file to install is chosen in, its path from the top
    /// of the drive.
    pub usb_drive: Option<UsbDrive>,
    pub drive: Folder,
    /// The entry the file page describes.
    pub file: Option<FileRow>,
    pub fastboot: Fastboot,
    pub erase: Erase,
    pub asked: Asked,
    /// The entry picked to copy or move, while a folder for it is looked
    /// for.
    pub clip: Option<Clip>,
    /// What is typed as an entry's new name.
    pub new_name: String,
    /// The text file the editor page shows, as typed so far.
    pub editor: Option<Editor>,
    /// Deleting the entry the file page shows, or the backup the restore
    /// page shows, was asked for; a swipe confirms it.
    pub asking_delete: bool,
    /// A copy or move waiting on what to do with the names taken where it
    /// goes, and those names.
    pub clash: Option<(Clip, String, Vec<String>)>,
    /// Work on files under way, or how it last ended.
    pub job: Option<FileJob>,
    /// Giving the data partition's files their SELinux labels under way, or
    /// how it last ended.
    pub relabel: Option<RelabelJob>,
    /// The filesystem page's partitions, as the runtime last read them, or
    /// why it could not; none until it has.
    pub filesystems: Option<Result<Vec<FsRow>, String>>,
    /// Which of them the page for one shows, and what it is to do to it:
    /// a repair, which leaves what it holds as it is, until another is
    /// chosen.
    pub fs_chosen: usize,
    pub fs_action: FsAction,
    /// Work on whole partitions under way, or how it last ended.
    pub part_work: Option<PartWork>,
    /// The phone's partitions, as the runtime last read them for the
    /// partitions page, or why it could not; none until it has.
    pub partitions: Option<Result<Vec<PartRow>, String>>,
    /// Which of them the page for one shows.
    pub part_chosen: usize,
    /// Where an update the system installed stands, as the runtime last
    /// read it.
    pub update: Standing,
    /// The WLAN, as the runtime last told it; none on a phone whose WLAN the
    /// recovery does not bring up.
    pub wlan: Option<Wlan>,
    /// The network the password page is for, and what is typed there.
    pub joining: Option<Network>,
    /// The network the details page is of, as it was found.
    pub details: Option<Network>,
    /// The network the page that adds one is adding.
    pub adding: Option<Adding>,
    /// The password typed on the password page or the page that adds a
    /// network, and whether it shows.
    pub password: String,
    pub show_password: bool,
    /// The phone maker's update server is known, and the update page asks
    /// it.
    pub update_server: bool,
    pub check: Check,
    pub have: Have,
    /// Downloading the newest system's full package, or how that last
    /// ended.
    pub download: Option<DownloadJob>,
    pub skyward_check: SkywardCheck,
    /// Which GitHub repository the Skyward update page asks first: the
    /// fork this build is adapted in, then the upstream repository.
    pub skyward_source: RepoSource,
    /// Updating Skyward, or how that last ended.
    pub skyward_job: Option<SkywardJob>,
    /// What is typed as the address to take a file from.
    pub sky_url: String,
    /// The downloads added, and how each of them stands.
    pub dl: Dl,
    /// The page the files are shared on, where it is served.
    pub share: Option<SkyShare>,
    /// How fast data went over the network joined in the last second.
    pub traffic: Traffic,
}

impl Default for State {
    fn default() -> Self {
        State {
            clipboard: String::new(),
            lists: 0,
            menu_page: 0,
            identity: 0,
            private: false,
            clear: [true, false, false, false],
            set_choice: None,
            engine: 0,
            look: Look::new(),
            link_menu: None,
            lang: Lang::Hans,
            language_chosen: false,
            dark: false,
            brightness: SLIDER_START,
            // Two minutes.
            screen_off: 3,
            follow_system_zone: true,
            time_zone: listed(FIRST_ZONE).expect("the first zone is one listed"),
            system_zone: None,
            now: 0,
            vibrate: true,
            vibration: SLIDER_START,
            file_transfer: true,
            mass: Mass::default(),
            reboot: 0,
            wipe: [false; WIPES.len()],
            cache_partition: false,
            phone_logs: 0,
            pattern: Vec::new(),
            confirm: 0.0,
            install: Install::Idle,
            source: Source::Computer,
            package_name: None,
            script_output: Vec::new(),
            check_signature: false,
            recovery_partitions: false,
            keep_recovery: true,
            reflash: None,
            mounts: Ok(Vec::new()),
            mount_failure: None,
            backup: [true, true, false, false, true],
            backup_to: Place::Storage,
            compress: false,
            verify: true,
            backups: Vec::new(),
            restore: None,
            backup_job: None,
            logs: [true, true],
            logs_to: 0,
            boot_slots: None,
            next_slot: None,
            dual_boot: false,
            systems: None,
            system_pick: None,
            systems_work: None,
            system_notice: None,
            data: Data::Closed,
            code: String::new(),
            search: String::new(),
            layer: Layer::Letters,
            held: None,
            files: Folder::new("/"),
            twin: Twin::default(),
            twin_sel: [Vec::new(), Vec::new()],
            twin_picking: [false, false],
            storage: Folder::new(""),
            usb_drive: None,
            drive: Folder::new(""),
            file: None,
            fastboot: Fastboot { running: false, link: UsbLink::Unplugged },
            erase: Erase::default(),
            asked: Asked::default(),
            clip: None,
            new_name: String::new(),
            editor: None,
            asking_delete: false,
            clash: None,
            job: None,
            relabel: None,
            filesystems: None,
            fs_chosen: 0,
            fs_action: FsAction::Repair,
            part_work: None,
            partitions: None,
            part_chosen: 0,
            update: Standing::None,
            wlan: None,
            joining: None,
            details: None,
            adding: None,
            password: String::new(),
            show_password: false,
            update_server: false,
            check: Check::Idle,
            have: Have::Nothing,
            download: None,
            skyward_check: SkywardCheck::Idle,
            skyward_source: RepoSource::Fork,
            skyward_job: None,
            sky_url: String::new(),
            dl: Dl::default(),
            share: None,
            picking: None,
            share_folder: String::new(),
            twin_scroll: [0.0; 2],
            list_size: 1,
            list_lines: 2,
            stamp: 0,
            show_perms: true,
            trash: true,
            trash_default: true,
            trash_days: 30,
            twin_left: "/".into(),
            twin_right: "/".into(),
            browser: Browser::new(),
            offline_folder: String::new(),
            offline: Vec::new(),
            offline_why: None,
            sites: Vec::new(),
            adblock: true,
            ads_ok: Vec::new(),
            blocked: 0,
            blocked_here: 0,
            traffic: Traffic::default(),
        }
    }
}

impl State {
    /// The key of the on-screen keyboard a finger holds down.
    pub fn key_held(&self) -> Option<Cap> {
        match self.held {
            Some(Action::Type(cap)) => Some(cap),
            _ => None,
        }
    }

    /// The folder the list on page `screen` shows: the file manager's, or
    /// a place's to choose a file to install in.
    pub fn folder(&self, screen: Screen) -> &Folder {
        match screen {
            Screen::FilesTwin => &self.twin.folders[self.twin.side],
            Screen::Files | Screen::FilesList | Screen::FilesGrid => &self.files,
            Screen::Choose(Place::Storage) => &self.storage,
            Screen::Choose(Place::UsbDrive) => &self.drive,
            other => unreachable!("{other:?} lists no folder"),
        }
    }

    pub(super) fn folder_mut(&mut self, screen: Screen) -> &mut Folder {
        match screen {
            Screen::FilesTwin => &mut self.twin.folders[self.twin.side],
            Screen::Files | Screen::FilesList | Screen::FilesGrid => &mut self.files,
            Screen::Choose(Place::Storage) => &mut self.storage,
            Screen::Choose(Place::UsbDrive) => &mut self.drive,
            other => unreachable!("{other:?} lists no folder"),
        }
    }

    /// Whether the files of `place` can be read: internal storage once it
    /// is open, a USB drive once the runtime shows it.
    pub fn place_open(&self, place: Place) -> bool {
        match place {
            Place::Storage => self.data.storage_open(),
            Place::UsbDrive => self.usb_drive == Some(UsbDrive::Shown),
        }
    }

    /// Whether a network is joined and has given an address.
    pub fn online(&self) -> bool {
        matches!(&self.wlan, Some(Wlan { joined: Some(j), .. }) if matches!(j.stage, Joining::Connected(_)))
    }

    /// The newest system the update server told of.
    pub fn newest(&self) -> Option<&Release> {
        match &self.check {
            Check::Answered(Some(r)) => Some(r),
            _ => None,
        }
    }

    /// Whether the full package is being downloaded.
    pub fn downloading(&self) -> bool {
        self.download.as_ref().is_some_and(|d| d.outcome.is_none())
    }

    /// Skyward's newest release, as GitHub told of it.
    pub fn skyward_newest(&self) -> Option<&Newest> {
        match &self.skyward_check {
            SkywardCheck::Answered(n) => Some(n),
            _ => None,
        }
    }

    /// Whether Skyward is being updated.
    pub fn updating_skyward(&self) -> bool {
        self.skyward_job.as_ref().is_some_and(|j| j.outcome.is_none())
    }

    /// Whether the phone has the page `screen`: the WLAN page where the
    /// recovery brings the phone's WLAN up, and updating Skyward where the
    /// phone also keeps its recovery in a partition of each slot.
    pub fn offers(&self, screen: Screen) -> bool {
        match screen {
            Screen::Wlan => self.wlan.is_some(),
            Screen::SkywardUpdate => self.wlan.is_some() && self.recovery_partitions,
            Screen::Systems => self.dual_boot,
            _ => true,
        }
    }
}
