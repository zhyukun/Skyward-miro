//! The twin file manager: two panes, each with a folder of its own, each
//! climbed and scrolled on its own, so a file can be worked on in one while
//! another is looked at in the other.

use super::*;

/// A folder's entries as the panes show them: folders first, then the order
/// chosen.
pub fn sorted(entries: Vec<FileRow>, sort: Sort) -> Vec<FileRow> {
    let mut entries = entries;
    let folder = |e: &FileRow| matches!(e.kind, FileKind::Folder { .. } | FileKind::Link { folder: true, .. });
    entries.sort_by(|a, b| {
        let (fa, fb) = (folder(a), folder(b));
        fb.cmp(&fa).then_with(|| match sort {
            Sort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            Sort::Size => b.size.cmp(&a.size),
            Sort::Time => b.modified.cmp(&a.modified),
        })
    });
    entries
}

impl App {
    /// The runtime listed `folder` for pane `side` of the twin file manager,
    /// at `listed` in Unix seconds, or could not: it becomes that pane's,
    /// scrolled where the pane left it.
    pub fn set_twin(&mut self, side: usize, folder: String, files: Result<Vec<FileRow>, String>, listed: i64) {
        let sort = self.state.twin.sort;
        let pane = &mut self.state.twin.folders[side];
        let scroll = pane.scroll_for(&folder);
        pane.path = folder;
        pane.entries = files.map(|entries| sorted(entries, sort));
        pane.listed = listed;
        self.state.twin.side = side;
        self.state.twin_scroll[side] = scroll;
        self.state.twin_sel[side].clear();
        self.state.twin_picking[side] = false;
        self.refresh();
    }

    /// An entry of one pane is touched: a folder opens in that pane, a text
    /// file opens to be read, and anything else shows what it is.
    pub(super) fn twin_open(&mut self, side: usize, i: usize, now: u64) -> Vec<Effect> {
        self.state.twin.side = side;
        let Some(entry) = self.state.twin.folders[side].entries.as_ref().ok().and_then(|entries| entries.get(i)).cloned() else {
            return Vec::new();
        };
        let path = self.state.twin.folders[side].inside(&entry.name);
        match entry.kind {
            FileKind::Folder { .. } | FileKind::Link { folder: true, .. } => {
                let scroll = self.state.twin_scroll[side];
                self.state.twin.folders[side].leave(scroll);
                vec![Effect::ReadTwin(side, path)]
            }
            FileKind::File if matches!(files::file_type(&entry.name), FileType::Text | FileType::Code) => vec![Effect::OpenText(path)],
            _ if installs(&entry) => self.install_opened(path, entry.size, now),
            FileKind::File | FileKind::Link { folder: false, .. } | FileKind::Special => {
                self.state.file = Some(entry);
                self.open(Screen::FileInfo);
                Vec::new()
            }
        }
    }

    /// A pane climbs to the folder it is in.
    pub(super) fn twin_up(&mut self, side: usize) -> Vec<Effect> {
        self.state.twin.side = side;
        match self.state.twin.folders[side].up() {
            Some(up) => vec![Effect::ReadTwin(side, up)],
            None => Vec::new(),
        }
    }

    /// A pane goes to the folder its path bar names, `depth` levels below
    /// the top of the path.
    pub(super) fn twin_ancestor(&mut self, side: usize, depth: usize) -> Vec<Effect> {
        self.state.twin.side = side;
        match self.state.twin.folders[side].ancestor(depth) {
            Some(path) => vec![Effect::ReadTwin(side, path)],
            None => Vec::new(),
        }
    }

    /// A pane is read again as it is now.
    pub(super) fn twin_refresh(&mut self, side: usize) -> Vec<Effect> {
        self.state.twin.side = side;
        vec![Effect::ReadTwin(side, self.state.twin.folders[side].path.clone())]
    }

    /// A pane starts picking, or stops and leaves what it picked.
    pub(super) fn twin_picking(&mut self, side: usize) {
        self.state.twin.side = side;
        let picking = !self.state.twin_picking[side];
        self.state.twin_picking[side] = picking;
        if !picking {
            self.state.twin_sel[side].clear();
        }
        self.refresh();
    }

    /// An entry of a pane is picked or left out while the pane picks.
    pub(super) fn twin_toggle(&mut self, side: usize, i: usize) {
        self.state.twin.side = side;
        let Some(name) = self.state.twin.folders[side].entries.as_ref().ok().and_then(|entries| entries.get(i)).map(|e| e.name.clone()) else {
            return;
        };
        let sel = &mut self.state.twin_sel[side];
        match sel.iter().position(|n| n == &name) {
            Some(at) => {
                sel.remove(at);
            }
            None => sel.push(name),
        }
        if sel.is_empty() {
            self.state.twin_picking[side] = false;
        }
        self.refresh();
    }

    /// Every entry of a pane is picked, or none is.
    pub(super) fn twin_all(&mut self, side: usize) {
        self.state.twin.side = side;
        let names: Vec<String> = self.state.twin.folders[side].entries.as_ref().map(|entries| entries.iter().map(|e| e.name.clone()).collect()).unwrap_or_default();
        if self.state.twin_sel[side].len() == names.len() {
            self.state.twin_sel[side].clear();
            self.state.twin_picking[side] = false;
        } else {
            self.state.twin_sel[side] = names;
            self.state.twin_picking[side] = true;
        }
        self.refresh();
    }

    /// What is picked in a pane is copied or moved into the other pane's
    /// folder.
    pub(super) fn twin_paste(&mut self, side: usize, op: FileOp) -> Vec<Effect> {
        self.state.twin.side = side;
        let into = self.state.twin.folders[1 - side].path.clone();
        let from = self.state.twin.folders[side].path.clone();
        let paths: Vec<String> = self.state.twin_sel[side].iter().map(|name| self.state.twin.folders[side].inside(name)).collect();
        // Nothing picked, or moved into where it already is: nothing to do.
        if paths.is_empty() || (op == FileOp::Move && into == from) {
            return Vec::new();
        }
        vec![Effect::TwinPaste { op, into, paths }]
    }

    /// What is picked in a pane is deleted.
    pub(super) fn twin_erase(&mut self, side: usize) -> Vec<Effect> {
        self.state.twin.side = side;
        let paths: Vec<String> = self.state.twin_sel[side].iter().map(|name| self.state.twin.folders[side].inside(name)).collect();
        if paths.is_empty() {
            return Vec::new();
        }
        vec![Effect::TwinRemove { paths }]
    }

    /// What a batch of work on the panes left picked is let go, once it has
    /// ended.
    pub fn twin_cleared(&mut self) {
        self.state.twin_sel = [Vec::new(), Vec::new()];
        self.state.twin_picking = [false, false];
        self.refresh();
    }

    /// The order both panes show is turned to the next one, what is listed
    /// reordered with it.
    pub(super) fn twin_sort(&mut self) {
        self.state.twin.sort = self.state.twin.sort.next();
        let sort = self.state.twin.sort;
        for pane in &mut self.state.twin.folders {
            if let Ok(entries) = &pane.entries {
                pane.entries = Ok(sorted(entries.clone(), sort));
            }
        }
        self.state.twin_scroll = [0.0; 2];
        self.refresh();
    }

    /// The two panes trade places: each takes the other's folder, the scroll
    /// it was left at, and what was picked in it, and the working pane moves
    /// to the other side with them.
    pub(super) fn twin_swap(&mut self) {
        self.state.twin.folders.swap(0, 1);
        self.state.twin_scroll.swap(0, 1);
        self.state.twin_sel.swap(0, 1);
        self.state.twin_picking.swap(0, 1);
        self.state.twin.side = 1 - self.state.twin.side;
        self.refresh();
    }
}
