//! The one text the recovery keeps to paste, in a file of its own beside
//! the settings: /metadata is there before the data partition opens, needs
//! no screen lock, and Skyward keeps it read-only save while a file is
//! written.

use anyhow::{Context, Result};
use skyward_block::mount;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::Path;

const METADATA: &str = "/metadata";
const FOLDER: &str = "/metadata/skyward";
const FILE: &str = "/metadata/skyward/clip.txt";
/// What a write goes into first, to be moved over the file whole.
const WRITING: &str = "/metadata/skyward/clip.txt.new";
/// What is kept of a text, in bytes: an address, a path, a line or two.
pub const MOST: usize = 8 * 1024;

/// What the clipboard holds, as of the last copy; nothing where there is no
/// file or it does not read.
pub fn read() -> String {
    match with_metadata(read_file) {
        Ok(text) => text,
        Err(e) => {
            let _ = skyward_sys::kmsg(&format!("the clipboard was not read: {e:#}"));
            String::new()
        }
    }
}

fn read_file() -> Result<String> {
    match fs::read_to_string(FILE) {
        Ok(text) => Ok(clipped(&text).to_string()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e).with_context(|| format!("read {FILE}")),
    }
}

/// Write `text` whole: into a file beside the clipboard's, flushed, then
/// moved over it, with /metadata writable only meanwhile.
pub fn write(text: &str) -> Result<()> {
    let text = clipped(text);
    with_metadata(|| {
        skyward_vab::metadata_writable(true)?;
        let wrote = write_file(text);
        let back = skyward_vab::metadata_writable(false);
        wrote?;
        back
    })
}

fn write_file(text: &str) -> Result<()> {
    fs::create_dir_all(FOLDER).with_context(|| format!("make {FOLDER}"))?;
    let mut file = File::create(WRITING).with_context(|| format!("make {WRITING}"))?;
    file.write_all(text.as_bytes()).with_context(|| format!("write {WRITING}"))?;
    file.sync_all().with_context(|| format!("write {WRITING}"))?;
    fs::rename(WRITING, FILE).with_context(|| format!("move {WRITING} over {FILE}"))?;
    File::open(FOLDER).and_then(|folder| folder.sync_all()).with_context(|| format!("write {FOLDER}"))
}

/// `text` as much of its start as is kept, cut where a character ends.
fn clipped(text: &str) -> &str {
    if text.len() <= MOST {
        return text;
    }
    let mut end = MOST;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Do `work` on /metadata, mounted read-only for the moment where it is not
/// mounted, as in fastboot, and taken away again after.
fn with_metadata<T>(work: impl FnOnce() -> Result<T>) -> Result<T> {
    let at = Path::new(METADATA);
    if mount::is_mount_point(at)? {
        return work();
    }
    mount::mount_ro(&Path::new(skyward_block::BY_NAME).join("metadata"), at)?;
    let done = work();
    mount::umount(at)?;
    done
}
