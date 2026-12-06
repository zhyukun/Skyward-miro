//! The partitions page: every partition the phone's table names, read and
//! shown as they are, and a page for one of them.

use super::*;

/// A partition as the runtime read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartRow {
    /// Its name, such as `boot_a`.
    pub name: String,
    /// The block device the name points at, such as `/dev/block/sda12`.
    pub device: String,
    /// Its size in bytes, where the kernel tells it.
    pub size: Option<u64>,
}

impl PartRow {
    /// The slot the name carries, where it carries one: the `a` or the `b`
    /// after the last `_`.
    pub fn slot(&self) -> Option<char> {
        let (head, tail) = self.name.rsplit_once('_')?;
        match (head.is_empty(), tail) {
            (false, "a") => Some('a'),
            (false, "b") => Some('b'),
            _ => None,
        }
    }
}

impl App {
    /// The partitions, as the runtime read them, or why it could not.
    pub fn set_partitions(&mut self, rows: Result<Vec<PartRow>, String>) {
        self.state.partitions = Some(rows);
        self.refresh();
    }

    /// How many partitions were read, where they were.
    pub fn part_count(&self) -> Option<usize> {
        Some(self.state.partitions.as_ref()?.as_ref().ok()?.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;

    fn rows() -> Vec<PartRow> {
        let row = |name: &str, size: Option<u64>| PartRow { name: name.into(), device: format!("/dev/block/sda{}", name.len()), size };
        vec![row("boot_a", Some(96 << 20)), row("boot_b", Some(96 << 20)), row("super", Some(9 << 30)), row("userdata", None)]
    }

    fn shown(app: &App) -> Option<PartRow> {
        app.state.partitions.as_ref().and_then(|r| r.as_ref().ok()).and_then(|r| r.get(app.state.part_chosen)).cloned()
    }

    #[test]
    fn the_partitions_page_reads_the_table_as_it_opens_and_opens_one_of_them() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Toolbox, W, H, PPD);
        assert_eq!(tap(&mut app, &f, &i, Action::Open(Screen::Partition)), vec![Effect::ReadPartitions]);
        assert_eq!(app.screen(), Screen::Partition);
        app.set_partitions(Ok(rows()));
        assert_eq!(app.part_count(), Some(4));
        tap(&mut app, &f, &i, Action::OpenPartition(2));
        assert_eq!(app.screen(), Screen::PartitionInfo);
        assert_eq!(shown(&app).map(|r| r.name), Some("super".to_string()));
        assert_eq!(shown(&app).and_then(|r| r.slot()), None, "no slot in its name");
        app.key(Key::Back, 0);
        assert_eq!(app.screen(), Screen::Partition);
        tap(&mut app, &f, &i, Action::OpenPartition(0));
        assert_eq!(shown(&app).and_then(|r| r.slot()), Some('a'));
        let frame = app.frame(&f, &i);
        assert!(frame.hits.iter().all(|h| !matches!(h.action, Action::Confirm(_))), "nothing on it writes");
    }

    #[test]
    fn a_table_that_cannot_be_read_says_why_and_offers_nothing_to_open() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Partition, W, H, PPD);
        app.set_partitions(Err("read /dev/block/by-name: No such file or directory".into()));
        assert_eq!(app.part_count(), None);
        let frame = app.frame(&f, &i);
        assert!(!frame.hits.iter().any(|h| matches!(h.action, Action::OpenPartition(_))));
    }
}
