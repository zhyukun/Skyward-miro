//! The mass storage page: the phone's disks, which of them go to the
//! computer, and what is out there now.

use super::*;

/// What the page says when the swipe is slid with nothing ticked.
pub const MASS_NONE_PICKED: Text = own("先勾一块盘", "先勾一塊碟", "Pick a disk first");

/// What going back is told while disks are out to the computer.
pub const MASS_STAY: Text = own(
    "磁盘还在电脑上，先收回来再离开",
    "磁碟還在電腦上，先收回來再離開",
    "The disks are still out to the computer; take them back before leaving",
);

/// A disk the page lists: its name, how large it is, what it calls itself,
/// and the partitions in it. The runtime fills these in; the page draws
/// them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MassDisk {
    /// The kernel's name, such as `sda`, which the runtime hands over.
    pub name: String,
    pub size: u64,
    pub model: Option<String>,
    pub partitions: Vec<String>,
    pub removable: bool,
}

/// What the mass storage page shows: the disks as last read, which of them
/// are ticked, and which are out to the computer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mass {
    /// The disks, or why the runtime could not read them.
    pub disks: Option<Result<Vec<MassDisk>, String>>,
    /// Which disks are ticked, by place in the list read.
    pub picked: Vec<bool>,
    /// The disks out to the computer now, by name; none for nothing out.
    pub out: Vec<String>,
    /// Why the last try did not go.
    pub failure: Option<String>,
}

impl Mass {
    /// Whether a disk is out to the computer.
    pub fn serving(&self) -> bool {
        !self.out.is_empty()
    }

    /// The disks ticked, by name.
    pub fn chosen(&self) -> Vec<String> {
        match &self.disks {
            Some(Ok(disks)) => disks.iter().zip(&self.picked).filter(|&(_, &on)| on).map(|(d, _)| d.name.clone()).collect(),
            _ => Vec::new(),
        }
    }

    /// The disk out to the computer with this name, where it is out.
    pub fn out_disk(&self, name: &str) -> Option<MassDisk> {
        match &self.disks {
            Some(Ok(disks)) => disks.iter().find(|d| d.name == name).cloned(),
            _ => None,
        }
    }
}

impl App {
    /// The runtime read the disks, or could not: keep them, ticking again
    /// the disks that were ticked before, and show the list if it changed.
    pub fn set_disks(&mut self, disks: Result<Vec<MassDisk>, String>) {
        let was = self.state.mass.chosen();
        let picked = match &disks {
            Ok(list) => list.iter().map(|d| was.contains(&d.name)).collect(),
            Err(_) => Vec::new(),
        };
        if self.state.mass.disks.as_ref() != Some(&disks) || self.state.mass.picked != picked {
            self.state.mass.disks = Some(disks);
            self.state.mass.picked = picked;
            self.refresh();
        }
    }

    /// The disks went out to the computer: the page says which, and the data
    /// partition is closed, its mount having been taken down to let the disk
    /// go.
    pub fn mass_out(&mut self, names: Vec<String>) {
        self.state.mass.out = names;
        self.state.mass.failure = None;
        self.state.data = Data::Closed;
        self.refresh();
    }

    /// The disks could not go out, or could not be taken back: the page says
    /// why.
    pub fn mass_failed(&mut self, why: String) {
        self.state.mass.failure = Some(why);
        self.refresh();
    }

    /// The disks are back: the page offers them again.
    pub fn mass_back(&mut self) {
        self.state.mass.out.clear();
        self.state.mass.failure = None;
        self.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;

    fn disk(name: &str, parts: usize) -> MassDisk {
        MassDisk { name: name.into(), size: 512 << 30, model: Some("UFS".into()), partitions: (1..=parts).map(|k| format!("{name}{k}")).collect(), removable: false }
    }

    /// The page, opened from the toolbox as a finger would.
    fn page(f: &Fonts, i: &DeviceInfo) -> App {
        let mut app = App::new(Screen::Home, W, H, PPD);
        tap(&mut app, f, i, Action::Open(Screen::Toolbox));
        tap(&mut app, f, i, Action::Open(Screen::MassStorage));
        app
    }

    #[test]
    fn the_toolbox_opens_the_page_and_asks_for_the_disks() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Home, W, H, PPD);
        tap(&mut app, &f, &i, Action::Open(Screen::Toolbox));
        assert_eq!(tap(&mut app, &f, &i, Action::Open(Screen::MassStorage)), vec![Effect::ReadDisks]);
        assert_eq!(app.screen(), Screen::MassStorage);
    }

    #[test]
    fn the_page_lists_what_the_runtime_read() {
        let (f, i) = (fonts(), info());
        let mut app = page(&f, &i);
        app.set_disks(Ok(vec![disk("sda", 3)]));
        assert_eq!(app.frame(&f, &i).title, "大容量模式");
        assert!(app.frame(&f, &i).hits.iter().any(|h| h.action == Action::MassPick(0)));
    }

    #[test]
    fn ticking_a_disk_names_it_to_hand_over() {
        let (f, i) = (fonts(), info());
        let mut app = page(&f, &i);
        app.set_disks(Ok(vec![disk("sda", 3), disk("sdb", 1)]));
        tap(&mut app, &f, &i, Action::MassPick(1));
        assert_eq!(app.state.mass.chosen(), vec!["sdb".to_string()]);
        tap(&mut app, &f, &i, Action::MassPick(1));
        assert!(app.state.mass.chosen().is_empty());
    }

    #[test]
    fn a_disk_out_is_taken_back_by_the_row() {
        let (f, i) = (fonts(), info());
        let mut app = page(&f, &i);
        app.set_disks(Ok(vec![disk("sda", 3)]));
        app.mass_out(vec!["sda".into()]);
        assert_eq!(tap(&mut app, &f, &i, Action::MassStop), vec![Effect::MassStop]);
        assert!(!app.frame(&f, &i).back, "the page stays while the disks are out");
        app.mass_back();
        assert!(!app.state.mass.serving());
    }

    #[test]
    fn going_back_waits_while_disks_are_out() {
        let (f, i) = (fonts(), info());
        let mut app = page(&f, &i);
        app.set_disks(Ok(vec![disk("sda", 3)]));
        app.mass_out(vec!["sda".into()]);
        app.key(Key::Back, 0);
        assert_eq!(app.screen(), Screen::MassStorage, "the page cannot be left while the disks are out");
        app.mass_back();
        app.key(Key::Back, 0);
        assert_eq!(app.screen(), Screen::Toolbox, "once they are back, back goes on");
    }
}
