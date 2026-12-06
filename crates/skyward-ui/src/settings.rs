//! The settings the pages keep from one start of the recovery to the next:
//! the Settings page's, the install page's options, what a backup takes and
//! where it goes, and which logs are exported where. They are kept as JSON,
//! each value as what it means, a language as its locale, a time in seconds,
//! a time zone by its name in the tz database, a part or a place by its
//! name, so a later version that lists them otherwise reads them the same.

use crate::app::{Look, Place, Site, State, SystemZone, ENGINES, IDENTITIES, SCREEN_OFF, TIME_ZONES};
use crate::Lang;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// How long settings stand unchanged before they are written, so a slider
/// dragged across the page is written once, after the hand stops.
pub const WAIT_MS: u64 = 2000;

/// The parts a backup takes, by name, in the order of the backup page.
const PARTS: [&str; 5] = ["boot", "system", "data", "media", "modem"];
/// Where a backup goes, by name.
const STORAGE: &str = "storage";
const USB_DRIVE: &str = "usb_drive";
/// The logs exported, and where they go, by name, in the order of the page
/// that exports them.
const LOGS: [&str; 2] = ["recovery", "kernel"];
const LOG_PLACES: [&str; 2] = ["temporary", "storage"];

/// The settings as they are kept. A value missing is the one a recovery
/// starts with, and one this version does not know is left out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The language chosen on the language page, as a locale; none while
    /// the pages speak the one the system names.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// The language the pages last spoke, as a locale, for a start that
    /// names none, as fastboot's does.
    pub spoken: Option<String>,
    pub dark: bool,
    /// The brightness slider's place, from 0 at its left end to 1.
    pub brightness: f32,
    /// How long the screen stays on with nothing touched, in seconds; 0
    /// keeps it on.
    pub screen_off: u64,
    /// The clock keeps the time zone the installed system is set to.
    pub follow_system_time_zone: bool,
    /// The time zone chosen on its pages, by its name in the tz database.
    pub time_zone: String,
    /// The time zone the installed system was last seen set to, by its
    /// name in the tz database, for a start before the data partition
    /// opens.
    pub system_time_zone: Option<String>,
    pub vibrate: bool,
    /// The vibration slider's place, from 0 at its left end to 1.
    pub vibration: f32,
    /// A computer connected over USB is offered internal storage.
    pub file_transfer: bool,
    pub install: Install,
    pub backup: Backup,
    pub logs: Logs,
    /// The file manager's own choices: how the rows are drawn, what a
    /// delete does with an entry, and where the two panes start.
    pub files: Files,
    /// The browser's: the bookmarks and history its pages list, and the
    /// look, search engine and identity last picked.
    pub browser: Browser,
    /// Sections a later version writes and this one does not read, kept as
    /// they came, so one going back writes them out again rather than
    /// losing them.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// How many addresses of the history are kept: the newest, since a
/// recovery's browser is read now and then, not every day.
pub const HISTORY_KEPT: usize = 200;
/// How many bookmarks are kept.
pub const BOOKMARKS_KEPT: usize = 200;

/// The browser's kept pages and choices, kept beside the settings page's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Browser {
    /// The addresses read, oldest first.
    pub history: Vec<String>,
    /// The addresses kept to open again, the last one first.
    pub bookmarks: Vec<String>,
    /// The search engine picked, by its place among [`ENGINES`].
    pub engine: usize,
    /// The identity a page is asked for under, by its place among
    /// [`IDENTITIES`].
    pub identity: usize,
    /// How the address bar is drawn.
    pub bar: Bar,
    /// The sites treated in ways of their own, the newest first.
    pub sites: Vec<SiteKept>,
    /// Whether links to ad and counting hosts are taken out of a page.
    pub adblock: bool,
    /// The hosts let through the blocker.
    pub ads_ok: Vec<String>,
}

/// One site as it is kept: the identity its pages are asked for under, and
/// whether they are read in the reader and kept out of the history.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteKept {
    pub host: String,
    /// A place in [`IDENTITIES`], or none to wear the browser's own.
    pub identity: Option<usize>,
    pub reader: bool,
    pub private: bool,
}

/// How many sites are kept; the ones added first go when the list is
/// longer.
pub const SITES_KEPT: usize = 100;

/// The address bar's look, as the look page's sliders set it: each from 0
/// at its left end to 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub round: f32,
    pub solid: f32,
    pub edge: f32,
    pub wide: f32,
    pub face: f32,
}

impl Default for Browser {
    fn default() -> Self {
        Browser {
            history: Vec::new(),
            bookmarks: Vec::new(),
            engine: 0,
            identity: 0,
            bar: Bar::default(),
            sites: Vec::new(),
            adblock: true,
            ads_ok: Vec::new(),
        }
    }
}

impl Default for Bar {
    /// What the bar looks like before the look page is touched, as
    /// [`Look::new`] has it.
    fn default() -> Self {
        let look = Look::new();
        Bar { round: look.round, solid: look.solid, edge: look.edge, wide: look.wide, face: look.face }
    }
}

/// The file manager's choices, kept beside the settings page's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Files {
    /// How large the rows are: 0 small, 1 as the list draws them, 2 large.
    pub size: usize,
    /// How many lines a name takes: 1, or 2 with the day under it.
    pub lines: usize,
    /// The day's form: 0 short, 1 to the second.
    pub stamp: usize,
    /// A row of the one-column list shows its permissions and size.
    pub perms: bool,
    /// Deleted entries go to a bin under the recovery's folder rather than
    /// away at once.
    pub trash: bool,
    /// The delete page ticks the bin by default.
    pub trash_default: bool,
    /// Days a binned entry stays before it is taken away; 0 keeps it.
    pub trash_days: u32,
    /// The folders the two panes start in.
    pub left: String,
    pub right: String,
    /// The folder the files are shared from; empty for the one the runtime
    /// makes.
    pub share: String,
}

impl Default for Files {
    fn default() -> Self {
        Files {
            size: 1,
            lines: 2,
            stamp: 0,
            perms: true,
            trash: true,
            trash_default: true,
            trash_days: 30,
            left: "/".into(),
            right: "/".into(),
            share: String::new(),
        }
    }
}

/// The install page's options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Install {
    /// A zip's install script runs only if the zip was signed with one of
    /// the phone's update keys.
    pub check_signature: bool,
    /// Skyward goes back into the recovery partitions an install writes
    /// over.
    pub keep_recovery: bool,
}

/// What a backup takes and where it goes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Backup {
    /// The parts it takes: boot, system, data and modem.
    pub parts: Vec<String>,
    /// Where it goes: storage, or usb_drive.
    pub to: String,
    pub compress: bool,
    pub verify: bool,
}

/// Which logs are exported, and where.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Logs {
    /// The logs: recovery and kernel.
    pub kinds: Vec<String>,
    /// Where they go: temporary, or storage.
    pub to: String,
}

impl Default for Settings {
    /// The settings a recovery starts with.
    fn default() -> Self {
        Settings::of(&State::default())
    }
}

impl Default for Install {
    fn default() -> Self {
        Settings::default().install
    }
}

impl Default for Backup {
    fn default() -> Self {
        Settings::default().backup
    }
}

impl Default for Logs {
    fn default() -> Self {
        Settings::default().logs
    }
}

impl Settings {
    /// The settings `state` holds.
    pub fn of(state: &State) -> Settings {
        Settings {
            language: state.language_chosen.then(|| state.lang.tag().to_string()),
            spoken: Some(state.lang.tag().to_string()),
            dark: state.dark,
            brightness: state.brightness,
            screen_off: SCREEN_OFF[state.screen_off].map_or(0, |ms| ms / 1000),
            follow_system_time_zone: state.follow_system_zone,
            time_zone: TIME_ZONES[state.time_zone].tz.to_string(),
            system_time_zone: state.system_zone.as_ref().map(|zone| zone.name.clone()),
            vibrate: state.vibrate,
            vibration: state.vibration,
            file_transfer: state.file_transfer,
            install: Install { check_signature: state.check_signature, keep_recovery: state.keep_recovery },
            backup: Backup {
                parts: names(&state.backup, &PARTS),
                to: match state.backup_to {
                    Place::Storage => STORAGE,
                    Place::UsbDrive => USB_DRIVE,
                }
                .to_string(),
                compress: state.compress,
                verify: state.verify,
            },
            logs: Logs { kinds: names(&state.logs, &LOGS), to: LOG_PLACES[state.logs_to].to_string() },
            files: Files {
                size: state.list_size,
                lines: state.list_lines,
                stamp: state.stamp,
                perms: state.show_perms,
                trash: state.trash,
                trash_default: state.trash_default,
                trash_days: state.trash_days,
                left: state.twin_left.clone(),
                right: state.twin_right.clone(),
                share: state.share_folder.clone(),
            },
            browser: Browser {
                history: kept_addresses(&state.browser.history, HISTORY_KEPT),
                bookmarks: kept_addresses(&state.browser.bookmarks, BOOKMARKS_KEPT),
                engine: state.engine.min(ENGINES.len() - 1),
                identity: state.identity.min(IDENTITIES.len() - 1),
                bar: Bar {
                    round: state.look.round,
                    solid: state.look.solid,
                    edge: state.look.edge,
                    wide: state.look.wide,
                    face: state.look.face,
                },
                sites: state
                    .sites
                    .iter()
                    .take(SITES_KEPT)
                    .map(|site| SiteKept { host: site.host.clone(), identity: site.identity, reader: site.reader, private: site.private })
                    .collect(),
                adblock: state.adblock,
                ads_ok: state.ads_ok.iter().take(SITES_KEPT).cloned().collect(),
            },
            extra: serde_json::Map::new(),
        }
    }

    /// Read settings as [`Settings::text`] writes them.
    pub fn read(text: &str) -> Result<Settings> {
        serde_json::from_str(text).context("read the settings")
    }

    /// The settings as their file holds them.
    pub fn text(&self) -> String {
        serde_json::to_string_pretty(self).expect("settings always make JSON") + "\n"
    }

    /// The language chosen on the language page.
    pub fn chosen(&self) -> Option<Lang> {
        self.language.as_deref().and_then(|tag| Lang::for_locale(tag).ok())
    }

    /// The language the pages last spoke.
    pub fn spoken(&self) -> Option<Lang> {
        self.spoken.as_deref().and_then(|tag| Lang::for_locale(tag).ok())
    }

    /// Put the settings into `state`, each that is one the pages can show:
    /// a slider's place between its ends, a time, a time zone, a part or a
    /// place they offer. Any other stays as it is.
    pub fn apply(&self, state: &mut State) {
        if let Some(lang) = self.chosen() {
            state.lang = lang;
            state.language_chosen = true;
        }
        state.dark = self.dark;
        if (0.0..=1.0).contains(&self.brightness) {
            state.brightness = self.brightness;
        }
        if let Some(at) = SCREEN_OFF.iter().position(|off| off.map_or(0, |ms| ms / 1000) == self.screen_off) {
            state.screen_off = at;
        }
        state.follow_system_zone = self.follow_system_time_zone;
        if let Some(at) = TIME_ZONES.iter().position(|zone| zone.tz == self.time_zone) {
            state.time_zone = at;
        }
        if let Some(zone) = self.system_time_zone.as_deref().and_then(|name| SystemZone::named(name).ok()) {
            state.system_zone = Some(zone);
        }
        state.vibrate = self.vibrate;
        if (0.0..=1.0).contains(&self.vibration) {
            state.vibration = self.vibration;
        }
        state.file_transfer = self.file_transfer;
        state.check_signature = self.install.check_signature;
        state.keep_recovery = self.install.keep_recovery;
        state.backup = picked(&self.backup.parts, &PARTS);
        match self.backup.to.as_str() {
            STORAGE => state.backup_to = Place::Storage,
            USB_DRIVE => state.backup_to = Place::UsbDrive,
            _ => {}
        }
        state.compress = self.backup.compress;
        state.verify = self.backup.verify;
        state.logs = picked(&self.logs.kinds, &LOGS);
        if let Some(at) = LOG_PLACES.iter().position(|place| *place == self.logs.to) {
            state.logs_to = at;
        }
        state.list_size = self.files.size.min(2);
        state.list_lines = self.files.lines.clamp(1, 2);
        state.stamp = self.files.stamp.min(1);
        state.show_perms = self.files.perms;
        state.trash = self.files.trash;
        state.trash_default = self.files.trash_default;
        state.trash_days = self.files.trash_days.min(3650);
        if self.files.left.starts_with('/') {
            state.twin_left = self.files.left.clone();
        }
        // A folder that is not a whole address of one is no folder at all.
        if self.files.share.starts_with('/') && !self.files.share.contains("..") {
            state.share_folder = self.files.share.clone();
        }
        if self.files.right.starts_with('/') {
            state.twin_right = self.files.right.clone();
        }
        state.browser.history = addresses(&self.browser.history, HISTORY_KEPT);
        state.browser.bookmarks = addresses(&self.browser.bookmarks, BOOKMARKS_KEPT);
        state.engine = self.browser.engine.min(ENGINES.len() - 1);
        state.identity = self.browser.identity.min(IDENTITIES.len() - 1);
        state.sites = self
            .browser
            .sites
            .iter()
            .take(SITES_KEPT)
            .filter(|site| known_host(&site.host))
            .map(|site| Site {
                host: site.host.to_ascii_lowercase(),
                identity: site.identity.map(|k| k.min(IDENTITIES.len() - 1)),
                reader: site.reader,
                private: site.private,
            })
            .collect();
        state.adblock = self.browser.adblock;
        state.ads_ok = self.browser.ads_ok.iter().take(SITES_KEPT).filter(|host| known_host(host)).map(|host| host.to_ascii_lowercase()).collect();
        let bar = &self.browser.bar;
        let now = &state.look;
        state.look = Look {
            round: if (0.0..=1.0).contains(&bar.round) { bar.round } else { now.round },
            solid: if (0.0..=1.0).contains(&bar.solid) { bar.solid } else { now.solid },
            edge: if (0.0..=1.0).contains(&bar.edge) { bar.edge } else { now.edge },
            wide: if (0.0..=1.0).contains(&bar.wide) { bar.wide } else { now.wide },
            face: if (0.0..=1.0).contains(&bar.face) { bar.face } else { now.face },
        };
    }
}

/// The names of those of `all` that are `ticked`.
fn names(ticked: &[bool], all: &[&str]) -> Vec<String> {
    all.iter().zip(ticked).filter(|&(_, &on)| on).map(|(name, _)| name.to_string()).collect()
}

/// Whether `host` reads as one a site is known by: a name with no room,
/// scheme, port or path in it.
fn known_host(host: &str) -> bool {
    !host.is_empty()
        && !host.contains("://")
        && !host.chars().any(|c| c.is_whitespace() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
}

/// The last `most` of `addresses`, as the history keeps them: what is kept
/// of an address is its start, so a long one is cut where a character ends.
fn kept_addresses(addresses: &[String], most: usize) -> Vec<String> {
    let start = addresses.len().saturating_sub(most);
    addresses[start..].iter().map(|address| address.chars().take(2048).collect()).collect()
}

/// The addresses `kept` holds, newest `most` of them, with nothing that is
/// not an address: the file may have been written by another hand.
fn addresses(kept: &[String], most: usize) -> Vec<String> {
    let start = kept.len().saturating_sub(most);
    kept[start..].iter().filter(|address| address.contains("://")).map(|address| address.chars().take(2048).collect()).collect()
}

/// Which of `all` the names `kept` tick.
fn picked<const N: usize>(kept: &[String], all: &[&str; N]) -> [bool; N] {
    all.map(|name| kept.iter().any(|k| k == name))
}

/// The networks the recovery joined and kept to join again as it starts, in
/// `/metadata/skyward/wifi.json`. A password is kept as it was typed: the
/// recovery has no keystore to seal one with, so the file is written for its
/// owner alone and the settings page says so.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wifi {
    /// The networks kept, the newest first.
    pub networks: Vec<WifiNetwork>,
    /// The name, in hex, of the network joined last: the one to join when
    /// the recovery starts.
    pub last: Option<String>,
}

/// One network kept.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WifiNetwork {
    /// The name's bytes in hex, since a name need not be text.
    pub ssid: String,
    /// The name as the screen shows it.
    pub name: String,
    /// `open`, `wep`, `psk` or `sae`.
    pub security: String,
    /// The password as typed, and empty for an open network.
    pub password: String,
    /// When it was last joined, in seconds since the epoch.
    pub at: u64,
}

/// How many networks are kept; the oldest goes when another is joined.
const WIFI_KEPT: usize = 16;

impl Wifi {
    /// The record of a name, given in hex, if one is kept.
    pub fn of(&self, ssid: &str) -> Option<&WifiNetwork> {
        self.networks.iter().find(|n| n.ssid == ssid)
    }

    /// Keep `network` in place of a record of the same name, first of all.
    pub fn keep(&mut self, network: WifiNetwork) {
        self.networks.retain(|n| n.ssid != network.ssid);
        self.last = Some(network.ssid.clone());
        self.networks.insert(0, network);
        self.networks.truncate(WIFI_KEPT);
    }

    /// Let a network go, given in hex; the last joined moves to the one
    /// kept before it.
    pub fn forget(&mut self, ssid: &str) {
        self.networks.retain(|n| n.ssid != ssid);
        if self.last.as_deref() == Some(ssid) {
            self.last = self.networks.first().map(|n| n.ssid.clone());
        }
    }

    /// The file's text.
    pub fn text(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into());
        text.push('\n');
        text
    }

    /// What a file held, or none where it does not read.
    pub fn read(text: &str) -> Option<Wifi> {
        serde_json::from_str(text).ok()
    }
}


/// What the settings file held as the recovery started.
#[derive(Debug, Clone, PartialEq)]
pub enum Kept {
    Settings(Box<Settings>),
    /// No settings: no file, or one that does not read as settings.
    Nothing,
    /// Where the file is could not be read; it is left alone this time.
    Unreadable,
}

impl Kept {
    /// The settings the file held, if it held any.
    pub fn settings(&self) -> Option<&Settings> {
        match self {
            Kept::Settings(settings) => Some(settings),
            Kept::Nothing | Kept::Unreadable => None,
        }
    }
}

/// Keeps the settings file in step with the settings the pages show:
/// what changed goes into it once it has stood unchanged for [`WAIT_MS`].
#[derive(Debug, Clone, PartialEq)]
pub struct Keeper {
    /// What the file holds; none while that is not known, when the file is
    /// left alone.
    holds: Option<Option<Settings>>,
    /// The settings the pages showed when last looked at, and since when;
    /// with no time once writing them failed, until they change.
    standing: Option<(Settings, Option<u64>)>,
}

impl Keeper {
    pub fn new(kept: &Kept) -> Keeper {
        let holds = match kept {
            Kept::Settings(settings) => Some(Some(settings.as_ref().clone())),
            Kept::Nothing => Some(None),
            Kept::Unreadable => None,
        };
        Keeper { holds, standing: None }
    }

    /// The settings to write at `now`, given those the pages `show`: none
    /// while they are what the file holds, or have stood unchanged for less
    /// than [`WAIT_MS`], or what the file holds is not known.
    pub fn due(&mut self, show: Settings, now: u64) -> Option<Settings> {
        let holds = self.holds.as_ref()?;
        if holds.as_ref() == Some(&show) {
            self.standing = None;
            return None;
        }
        match &self.standing {
            Some((stood, since)) if *stood == show => since.filter(|&since| now >= since + WAIT_MS).map(|_| show),
            _ => {
                self.standing = Some((show, Some(now)));
                None
            }
        }
    }

    /// `settings` are in the file now.
    pub fn written(&mut self, settings: Settings) {
        self.holds = Some(Some(settings));
        self.standing = None;
    }

    /// Writing the settings failed: they are written again once they change.
    pub fn failed(&mut self) {
        if let Some((_, since)) = &mut self.standing {
            *since = None;
        }
    }

    /// The place the file is kept may have been made afresh, as erasing all
    /// data makes it: the settings the pages show are written there again.
    pub fn remade(&mut self) {
        self.holds = Some(None);
        self.standing = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::listed;

    /// Where a zone is in [`TIME_ZONES`], by its name in the tz database.
    fn zone(tz: &str) -> usize {
        listed(tz).expect("a zone listed")
    }

    #[test]
    fn the_settings_go_round_through_their_file() {
        let state = State {
            lang: Lang::En,
            language_chosen: true,
            dark: true,
            brightness: 0.7,
            screen_off: 6,
            follow_system_zone: false,
            time_zone: zone("America/New_York"),
            system_zone: Some(SystemZone::named("Asia/Kabul").unwrap()),
            vibrate: false,
            vibration: 0.4,
            file_transfer: false,
            check_signature: true,
            keep_recovery: false,
            backup: [false, true, true, true, false],
            backup_to: Place::UsbDrive,
            compress: true,
            verify: false,
            logs: [false, true],
            logs_to: 1,
            ..State::default()
        };
        let kept = Settings::read(&Settings::of(&state).text()).unwrap();
        let mut back = State::default();
        kept.apply(&mut back);
        assert_eq!(Settings::of(&back), Settings::of(&state));
        assert_eq!((back.lang, back.screen_off, back.time_zone), (Lang::En, 6, zone("America/New_York")));
        assert!(!back.follow_system_zone);
        assert_eq!(back.system_zone, state.system_zone, "a zone of the system's that the pages do not list");
    }

    #[test]
    fn each_value_is_kept_as_what_it_means() {
        let system = Some(SystemZone::named("Europe/Rome").unwrap());
        let state = State { screen_off: 3, time_zone: zone("Asia/Hong_Kong"), system_zone: system, backup: [true, false, false, false, true], ..State::default() };
        let text = Settings::of(&state).text();
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json["screen_off"], 120, "two minutes, in seconds");
        assert_eq!(json["time_zone"], "Asia/Hong_Kong");
        assert_eq!(json["follow_system_time_zone"], true, "the system's zone is followed until one is chosen");
        assert_eq!(json["system_time_zone"], "Europe/Rome", "by the name the system gives it");
        assert_eq!(json["backup"]["parts"], serde_json::json!(["boot", "modem"]));
        assert_eq!(json["logs"]["to"], "temporary");
        assert_eq!(json["spoken"], "zh-Hans");
        assert!(json.get("language").is_none(), "no language is chosen until one is");
        let never = Settings::of(&State { screen_off: SCREEN_OFF.len() - 1, ..State::default() });
        assert_eq!(never.screen_off, 0, "a screen that stays on");
    }

    #[test]
    fn what_a_file_leaves_out_is_what_a_recovery_starts_with() {
        let kept = Settings::read(r#"{ "dark": true, "backup": { "compress": true }, "colour": "blue" }"#).unwrap();
        let mut state = State::default();
        kept.apply(&mut state);
        assert!(state.dark && state.compress);
        assert_eq!(Settings::of(&state), Settings { dark: true, backup: Backup { compress: true, ..Backup::default() }, ..Settings::default() });
        assert!(!state.language_chosen);
        assert!(Settings::read("dark = true").is_err(), "not JSON");
    }

    #[test]
    fn the_folder_files_are_shared_from_goes_round_through_the_file() {
        let mut state = State::default();
        state.share_folder = "/sdcard/DCIM".into();
        let kept = Settings::read(&Settings::of(&state).text()).unwrap();
        let mut back = State::default();
        kept.apply(&mut back);
        assert_eq!(back.share_folder, "/sdcard/DCIM", "the folder comes back");

        // An address that is not a whole folder is left out, so the
        // runtime's own folder is used.
        let mut state = State::default();
        state.share_folder = String::new();
        assert_eq!(Settings::of(&state).files.share, "", "no folder kept while none is chosen");

        let kept = Settings::read(r#"{ "files": { "share": "sdcard/../data" } }"#).unwrap();
        let mut back = State::default();
        kept.apply(&mut back);
        assert_eq!(back.share_folder, "", "a way out of the tree is no folder");
    }

    #[test]
    fn values_the_pages_cannot_show_leave_the_state_as_it_is() {
        let kept = Settings {
            language: Some("not a locale".into()),
            brightness: 17.5,
            vibration: f32::NAN,
            screen_off: 7,
            time_zone: "Mars/Olympus".into(),
            system_time_zone: Some("Mars/Olympus".into()),
            backup: Backup { parts: vec!["boot".into(), "photos".into()], to: "cloud".into(), ..Backup::default() },
            logs: Logs { kinds: vec!["kernel".into()], to: "printer".into() },
            ..Settings::default()
        };
        let mut state = State::default();
        kept.apply(&mut state);
        let start = State::default();
        assert_eq!((state.brightness, state.vibration), (start.brightness, start.vibration));
        assert_eq!((state.screen_off, state.time_zone, state.backup_to, state.logs_to), (start.screen_off, start.time_zone, start.backup_to, start.logs_to));
        assert!(!state.language_chosen);
        assert_eq!(state.system_zone, None, "a zone the recovery carries no rules for");
        assert_eq!(state.backup, [true, false, false, false, false], "a part this version has not is left out");
        assert_eq!(state.logs, [false, true]);
    }

    #[test]
    fn the_browser_s_marks_and_look_go_round_through_the_file() {
        let mut state = State::default();
        state.browser.history = vec!["http://example.com/a".into(), "http://example.com/b".into()];
        state.browser.bookmarks = vec!["http://example.com/b".into()];
        state.engine = 2;
        state.identity = 3;
        state.look.round = 0.25;
        state.look.wide = 0.75;
        let kept = Settings::read(&Settings::of(&state).text()).unwrap();
        let mut back = State::default();
        kept.apply(&mut back);
        assert_eq!(back.browser.history, state.browser.history, "the pages read are back, oldest first");
        assert_eq!(back.browser.bookmarks, state.browser.bookmarks, "and the ones kept to open again");
        assert_eq!((back.engine, back.identity), (2, 3), "with the search engine and identity picked");
        assert_eq!((back.look.round, back.look.wide), (0.25, 0.75), "and the bar as it was drawn");
        assert_eq!(Settings::of(&back), Settings::of(&state));
    }

    #[test]
    fn the_sites_treated_of_their_own_go_round_through_the_file() {
        let mut state = State::default();
        state.sites = vec![
            Site { host: "bbs.gfan.com".into(), identity: Some(2), reader: true, private: false },
            Site::new("example.com"),
        ];
        let kept = Settings::read(&Settings::of(&state).text()).unwrap();
        let mut back = State::default();
        kept.apply(&mut back);
        assert_eq!(back.sites, state.sites, "each site with the ways it is treated");
    }

    #[test]
    fn a_browser_file_naming_more_than_the_pages_offer_keeps_what_they_do() {
        let kept = Settings {
            browser: Browser {
                history: std::iter::once("not an address".to_string())
                    .chain((0..HISTORY_KEPT + 5).map(|k| format!("http://example.com/{k}")))
                    .collect(),
                bookmarks: vec!["not an address".into(), "https://example.com/kept".into()],
                engine: 9,
                identity: 9,
                bar: Bar { round: 3.0, solid: -1.0, edge: 0.4, ..Bar::default() },
                sites: vec![
                    SiteKept { host: "EXAMPLE.com".into(), identity: Some(9), reader: true, private: true },
                    SiteKept { host: "not a host/with a path".into(), ..SiteKept::default() },
                ],
                adblock: false,
                ads_ok: vec!["example.com".into(), "not a host".into()],
            },
            ..Settings::default()
        };
        let mut state = State::default();
        let start = State::default();
        kept.apply(&mut state);
        assert_eq!(state.browser.history.len(), HISTORY_KEPT, "the newest of a long history");
        assert_eq!(state.browser.history[HISTORY_KEPT - 1], format!("http://example.com/{}", HISTORY_KEPT + 4));
        assert_eq!(state.browser.bookmarks, vec!["https://example.com/kept".to_string()], "nothing that is not an address");
        assert_eq!((state.engine, state.identity), (ENGINES.len() - 1, IDENTITIES.len() - 1), "a place among those offered");
        assert_eq!((state.look.round, state.look.solid), (start.look.round, start.look.solid), "and a slider where it was");
        assert_eq!(state.look.edge, 0.4);
        assert_eq!(state.sites.len(), 1, "a host is kept, anything else is not");
        assert_eq!(state.sites[0].host, "example.com", "in lower case");
        assert_eq!(state.sites[0].identity, Some(IDENTITIES.len() - 1), "a place among those offered");
        assert!(state.sites[0].reader && state.sites[0].private);
        assert!(!state.adblock, "the blocker as it was left");
        assert_eq!(state.ads_ok, ["example.com"], "and the sites let through, nothing else");
    }

    #[test]
    fn changed_settings_are_written_once_they_have_stood_for_a_moment() {
        let mut keeper = Keeper::new(&Kept::Settings(Box::default()));
        assert_eq!(keeper.due(Settings::default(), 0), None, "what the file holds is not written again");
        let dark = Settings { dark: true, ..Settings::default() };
        assert_eq!(keeper.due(dark.clone(), 1_000), None);
        let dim = Settings { brightness: 0.5, ..dark.clone() };
        assert_eq!(keeper.due(dim.clone(), 2_500), None, "a change waits again");
        assert_eq!(keeper.due(dim.clone(), 4_000), None);
        assert_eq!(keeper.due(dim.clone(), 4_500), Some(dim.clone()), "having stood for the wait since the last change");
        keeper.written(dim.clone());
        assert_eq!(keeper.due(dim.clone(), 9_000), None, "and once");
        assert_eq!(keeper.due(Settings::default(), 9_000), None, "going back starts another wait");
        assert_eq!(keeper.due(Settings::default(), 11_000), Some(Settings::default()));
    }

    #[test]
    fn settings_that_failed_to_be_written_wait_for_the_next_change() {
        let mut keeper = Keeper::new(&Kept::Nothing);
        let dark = Settings { dark: true, ..Settings::default() };
        keeper.due(dark.clone(), 0);
        assert_eq!(keeper.due(dark.clone(), 2_000), Some(dark.clone()), "an empty file takes what the pages show");
        keeper.failed();
        assert_eq!(keeper.due(dark.clone(), 60_000), None, "not tried at every look");
        let light = Settings::default();
        keeper.due(light.clone(), 61_000);
        assert_eq!(keeper.due(light.clone(), 63_000), Some(light));
    }

    #[test]
    fn a_file_that_could_not_be_read_is_left_alone_until_its_place_is_made_afresh() {
        let mut keeper = Keeper::new(&Kept::Unreadable);
        let dark = Settings { dark: true, ..Settings::default() };
        keeper.due(dark.clone(), 0);
        assert_eq!(keeper.due(dark.clone(), 10_000), None);
        keeper.remade();
        keeper.due(dark.clone(), 10_000);
        assert_eq!(keeper.due(dark.clone(), 12_000), Some(dark.clone()));
        keeper.written(dark.clone());
        keeper.remade();
        keeper.due(dark.clone(), 20_000);
        assert_eq!(keeper.due(dark.clone(), 22_000), Some(dark), "erasing takes the file with it, so it is written again");
    }
}
