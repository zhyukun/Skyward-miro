//! The phone's disks handed to a computer over the USB port: each chosen
//! disk becomes a LUN of a mass storage function, so the computer sees a
//! whole disk with the partitions that sit in it, and reads and writes them.
//!
//! Nothing of a disk goes out while any of its partitions is mounted: the
//! kernel refuses a LUN whose backing device is busy, so every mount under
//! the disk is taken down first, and the page says so.

use crate::{prop, set_prop, usb};
use anyhow::{bail, ensure, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The gadget the recovery's init builds, and the configuration inside it.
const GADGET: &str = "/config/usb_gadget/g1";
const CONFIG: &str = "configs/b.1";
/// How long the port may take to let go of its functions, or take them up.
const PORT_TIMEOUT: Duration = Duration::from_secs(8);
/// The property the page reads to know what is out.
const OUT: &str = "skyward.usb.mass";

/// A disk the page offers: its name, how large it is, what it calls itself,
/// and the partitions it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    /// The kernel's name, such as `sda`: `/dev/block/<name>` is the disk.
    pub name: String,
    /// Its size in bytes.
    pub size: u64,
    /// What the disk calls itself, where it says.
    pub model: Option<String>,
    /// The partitions in it, by name, `sda1` and the like.
    pub partitions: Vec<String>,
    /// Whether the disk can be taken out, as a card can.
    pub removable: bool,
}

impl Disk {
    /// What the page writes under the name: the size, and what the disk
    /// holds.
    pub fn detail(&self) -> (u64, usize) {
        (self.size, self.partitions.len())
    }
}

/// The disks the phone has, in the order the kernel names them, leaving out
/// what is not a disk of its own: loops, ramdisks, the mapper's devices and
/// the device-mapper disks made over another.
pub fn disks() -> Result<Vec<Disk>> {
    let mut out = Vec::new();
    let blocks = fs::read_dir("/sys/block").context("read /sys/block")?;
    for entry in blocks {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_disk(&name) {
            continue;
        }
        let dir = entry.path();
        let sectors: u64 = read(&dir.join("size"))?.parse().context("a disk's size in sectors")?;
        let model = read(&dir.join("device/model")).ok().filter(|m| !m.is_empty());
        let removable = read(&dir.join("removable")).map(|r| r == "1").unwrap_or(false);
        let mut partitions = Vec::new();
        for part in fs::read_dir(&dir).with_context(|| format!("read {name}'s partitions"))? {
            let part = part?;
            let part_name = part.file_name().to_string_lossy().into_owned();
            if part.path().is_dir() && is_partition(&name, &part_name) {
                partitions.push(part_name);
            }
        }
        partitions.sort_by_key(|p| partition_number(p));
        out.push(Disk { name, size: sectors * 512, model, partitions, removable });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// The disks out now, as the property kept, empty for none.
pub fn out() -> Vec<String> {
    prop(OUT).map(|v| v.split(',').filter(|s| !s.is_empty()).map(str::to_string).collect()).unwrap_or_default()
}

/// Hand `names` to the computer, one LUN each, after taking every mount of
/// theirs down. The port goes to `none` first, so adbd and file transfer
/// let their functions go before the mass storage ones are added.
pub fn serve(names: &[String]) -> Result<()> {
    ensure!(!names.is_empty(), "no disk was chosen");
    let gadget = Path::new(GADGET);
    ensure!(gadget.is_dir(), "this phone's recovery builds no USB gadget at {GADGET}");
    let mut taken = Vec::new();
    for name in names {
        let disk = device(name)?;
        ensure!(disk.exists(), "{name} is not a disk this phone has");
        unmount_disk(name).with_context(|| format!("take {name}'s partitions down"))?;
        taken.push((name.clone(), disk));
    }
    if let Err(e) = hand_over(gadget, &taken) {
        // A half-made gadget holds the disks open and leaves the port
        // without adb; both are put back before the page says why.
        let _ = take_back();
        return Err(e);
    }
    // The page keeps what is out itself; the property only tells a later
    // start, so a refused write leaves the disks out all the same.
    let _ = set_prop(OUT, &taken.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(","));
    Ok(())
}

/// Build the mass storage functions over `taken` and give them the port.
fn hand_over(gadget: &Path, taken: &[(String, PathBuf)]) -> Result<()> {
    // The port lets go of adb and of file transfer, and every function
    // goes off with it.
    usb::set("none", PORT_TIMEOUT).context("take the USB port down")?;
    clear(gadget).context("clear the gadget's functions")?;
    for (k, (name, disk)) in taken.iter().enumerate() {
        let function = gadget.join(format!("functions/mass_storage.{k}"));
        fs::create_dir_all(&function).with_context(|| format!("add a mass storage function for {name}"))?;
        write(&function.join("lun.0/file"), &disk.to_string_lossy())?;
        write(&function.join("lun.0/removable"), "0")?;
        write(&function.join("lun.0/cdrom"), "0")?;
        // Named apart from init's own functions (f1 is MTP, f2 adb), so
        // neither side tears the other's link away.
        let link = gadget.join(CONFIG).join(format!("mass{k}"));
        std::os::unix::fs::symlink(&function, &link)
            .with_context(|| format!("link {name} into the port's configuration"))?;
    }
    let controller = controller()?;
    write(&gadget.join("UDC"), &controller).with_context(|| format!("give the port to {controller}"))?;
    Ok(())
}

/// Where `/dev` names the disk `name`: under `/dev/block`, as Android's
/// ueventd makes it, or under `/dev` where it does not.
fn device(name: &str) -> Result<PathBuf> {
    let under_block = Path::new("/dev/block").join(name);
    match under_block.exists() {
        true => Ok(under_block),
        false => Ok(Path::new("/dev").join(name)),
    }
}

/// Take the disks back: the functions go off, the port goes back to adb,
/// and the page says nothing is out.
pub fn release() -> Result<()> {
    take_back()
}

/// Unbind the port, close every LUN's backing file, take the functions off,
/// and give the port back to adb. The port comes back first: a failure on
/// the way must not leave the phone without adb.
fn take_back() -> Result<()> {
    let gadget = Path::new(GADGET);
    let unbound = write(&gadget.join("UDC"), "");
    let closed = close_luns(gadget);
    let cleared = clear(gadget);
    let _ = set_prop(OUT, "");
    let back = usb::switch(usb::resting(), PORT_TIMEOUT).context("give the port back to adb");
    back?;
    unbound?;
    closed?;
    // The partitions the handing over took down are mounted again, so the
    // recovery keeps working without a restart.
    remount_taken();
    cleared
}

/// Close every mass storage LUN's backing file. A LUN still open keeps its
/// block device busy, every mount of it failing with EBUSY until the phone
/// restarts.
fn close_luns(gadget: &Path) -> Result<()> {
    let mut first: Option<std::io::Error> = None;
    if let Ok(entries) = fs::read_dir(gadget.join("functions")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("mass_storage.")
                && let Err(e) = fs::write(entry.path().join("lun.0/file"), "")
            {
                first.get_or_insert(e);
            }
        }
    }
    match first {
        Some(e) => Err(anyhow::Error::new(e).context("close a disk's backing file")),
        None => Ok(()),
    }
}

/// Take every mass storage function off the gadget, and the links to it.
fn clear(gadget: &Path) -> Result<()> {
    // Links are found by what they point at, whatever they are named.
    if let Ok(entries) = fs::read_dir(gadget.join(CONFIG)) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(target) = fs::read_link(&path)
                && target.to_string_lossy().contains("mass_storage")
            {
                let _ = fs::remove_file(&path);
            }
        }
    }
    let mut first: Option<std::io::Error> = None;
    if let Ok(entries) = fs::read_dir(gadget.join("functions")) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("mass_storage.") {
                let dir = entry.path();
                // The backing file goes first: configfs refuses the folder
                // while a LUN holds a disk open.
                let _ = fs::write(dir.join("lun.0/file"), "");
                if let Err(e) = fs::remove_dir(&dir) {
                    first.get_or_insert(e);
                }
            }
        }
    }
    match first {
        Some(e) => Err(anyhow::Error::new(e).context("take a mass storage function off")),
        None => Ok(()),
    }
}

/// The port's controller, the one file init names in `sys.usb.controller`.
fn controller() -> Result<String> {
    if let Some(name) = prop("sys.usb.controller").filter(|n| !n.is_empty()) {
        return Ok(name);
    }
    let entries = fs::read_dir("/sys/class/udc").context("read /sys/class/udc")?;
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.is_empty() {
            return Ok(name);
        }
    }
    bail!("this phone's port names no controller")
}

/// A mount taken down to let a disk go, put back once the disks are back.
struct Taken {
    source: String,
    point: String,
    fstype: String,
    options: String,
}

/// The mounts this run took down, in the order they were taken down.
static TAKEN: std::sync::Mutex<Vec<Taken>> = std::sync::Mutex::new(Vec::new());

/// Take down every mount whose device is in `disk`, longest path first, so
/// that a mount inside another goes before the one holding it. What was
/// taken down is kept, to be put back when the disk is.
fn unmount_disk(disk: &str) -> Result<()> {
    let mounts = fs::read_to_string("/proc/mounts").context("read /proc/mounts")?;
    let mut taken = Vec::new();
    for line in mounts.lines() {
        let mut fields = line.split_whitespace();
        let (source, point) = (fields.next().unwrap_or_default(), fields.next().unwrap_or_default());
        let (fstype, options) = (fields.next().unwrap_or_default(), fields.next().unwrap_or_default());
        if source.is_empty() || point.is_empty() || !source.starts_with("/dev/block/") {
            continue;
        }
        let node = source.rsplit('/').next().unwrap_or_default();
        // A whole disk is taken down as well, for one mounted without a
        // partition table.
        if node == disk || is_partition(disk, node) || (node.starts_with("dm-") && mapped_from(node, disk)) {
            taken.push(Taken {
                source: source.to_string(),
                point: point.to_string(),
                fstype: fstype.to_string(),
                options: options.to_string(),
            });
        }
    }
    taken.sort_by_key(|t| std::cmp::Reverse(t.point.len()));
    // Kept for the disks to be given back as they were, even if one of them
    // is only half given.
    if let Ok(mut kept) = TAKEN.lock() {
        kept.extend(taken.iter().map(|t| Taken {
            source: t.source.clone(),
            point: t.point.clone(),
            fstype: t.fstype.clone(),
            options: t.options.clone(),
        }));
    }
    for t in &taken {
        let name = std::ffi::CString::new(t.point.clone()).context("a mount point without NUL")?;
        // Detached: the files are unmounted now, and go once nothing holds
        // them, which no program of the recovery should.
        let done = unsafe { libc::umount2(name.as_ptr(), libc::MNT_DETACH) };
        if done != 0 {
            bail!("unmount {}: {}", t.point, std::io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Put back every mount the handing over took down, so the recovery sees its
/// partitions again without a restart. The LUNs let their disks go as the
/// kernel gets to it, so a mount that finds one still busy is tried again.
fn remount_taken() {
    let taken: Vec<Taken> = match TAKEN.lock() {
        Ok(mut kept) => kept.drain(..).collect(),
        Err(_) => Vec::new(),
    };
    for t in taken {
        let _ = fs::create_dir_all(&t.point);
        match mount_back(&t) {
            Ok(()) => {
                let _ = crate::kmsg(&format!("mass: {} is back on {}", t.source, t.point));
            }
            Err(why) => {
                let _ = crate::kmsg(&format!("mass: {} stays off {}: {why}", t.source, t.point));
            }
        }
    }
}

/// Mount one taken-down mount back as `/proc/mounts` had it, trying again
/// while the disk is still held. The options are split into the flags the
/// kernel takes apart from the mount and what the filesystem itself is told.
fn mount_back(t: &Taken) -> Result<()> {
    let (Ok(source), Ok(point), Ok(fstype)) = (
        std::ffi::CString::new(t.source.clone()),
        std::ffi::CString::new(t.point.clone()),
        std::ffi::CString::new(t.fstype.clone()),
    ) else {
        bail!("a name with NUL in it");
    };
    let (flags, told) = flags_of(&t.options);
    let data = std::ffi::CString::new(told).context("mount options with NUL in them")?;
    let mut last = None;
    // A LUN closing is done as the kernel's work runs, not by the write that
    // closes it: a couple of seconds covers a disk that is still let go.
    for attempt in 0..12 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(250));
        }
        let done = unsafe { libc::mount(source.as_ptr(), point.as_ptr(), fstype.as_ptr(), flags, data.as_ptr().cast()) };
        if done == 0 {
            return Ok(());
        }
        last = Some(std::io::Error::last_os_error());
        if last.as_ref().is_some_and(|e| e.raw_os_error() != Some(libc::EBUSY)) {
            break;
        }
    }
    Err(anyhow::Error::new(last.unwrap_or_else(|| std::io::Error::from_raw_os_error(libc::EIO))))
}

/// The flags and the filesystem's own options in a `/proc/mounts` option
/// list. What the virtual filesystem reads itself is taken out of the list;
/// `seclabel` is left out, being what the kernel put there rather than a
/// choice the mount can be given.
fn flags_of(options: &str) -> (libc::c_ulong, String) {
    let mut flags: libc::c_ulong = 0;
    let mut told = Vec::new();
    for option in options.split(',') {
        match option {
            "" => {}
            "ro" => flags |= libc::MS_RDONLY,
            "rw" => flags &= !libc::MS_RDONLY,
            "nosuid" => flags |= libc::MS_NOSUID,
            "nodev" => flags |= libc::MS_NODEV,
            "noexec" => flags |= libc::MS_NOEXEC,
            "noatime" => flags |= libc::MS_NOATIME,
            "nodiratime" => flags |= libc::MS_NODIRATIME,
            "relatime" => flags |= libc::MS_RELATIME,
            "strictatime" => flags |= libc::MS_STRICTATIME,
            "sync" => flags |= libc::MS_SYNCHRONOUS,
            "dirsync" => flags |= libc::MS_DIRSYNC,
            "lazytime" => flags |= libc::MS_LAZYTIME,
            "silent" => flags |= libc::MS_SILENT,
            "seclabel" => {}
            other => told.push(other),
        }
    }
    (flags, told.join(","))
}

/// Whether the device-mapper disk `dm` is made over `disk`.
fn mapped_from(dm: &str, disk: &str) -> bool {
    let slaves = PathBuf::from("/sys/block").join(dm).join("slaves");
    fs::read_dir(slaves)
        .map(|entries| {
            entries.flatten().any(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name == disk || is_partition(disk, &name)
            })
        })
        .unwrap_or(false)
}

/// Whether `name` is a disk of its own the page offers.
fn is_disk(name: &str) -> bool {
    if ["loop", "ram", "zram", "dm-", "md", "sr", "fd"].iter().any(|p| name.starts_with(p)) {
        return false;
    }
    if name.starts_with("mmcblk") || name.starts_with("nvme") {
        return !name.contains('p');
    }
    if let Some(rest) = name.strip_prefix("sd") {
        return !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphabetic());
    }
    false
}

/// Whether `part` is a partition of `disk`: `sda1` of `sda`, `mmcblk0p1` of
/// `mmcblk0`.
fn is_partition(disk: &str, part: &str) -> bool {
    let Some(rest) = part.strip_prefix(disk) else { return false };
    let rest = rest.strip_prefix('p').unwrap_or(rest);
    !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit())
}

/// A partition's number, for putting the list in order.
fn partition_number(part: &str) -> u32 {
    part.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().unwrap_or(u32::MAX)
}

/// A file's first line, trimmed.
fn read(path: &Path) -> Result<String> {
    let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
    Ok(text.trim().to_string())
}

/// Put `value` in the file at `path`, as a kernel attribute takes it.
fn write(path: &Path, value: &str) -> Result<()> {
    fs::write(path, value).with_context(|| format!("write {} to {}", value, path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_is_told_from_what_sits_in_it() {
        assert!(is_disk("sda"));
        assert!(is_disk("sdb"));
        assert!(is_disk("mmcblk0"));
        assert!(!is_disk("loop0"));
        assert!(!is_disk("sda1"));
        assert!(!is_disk("mmcblk0p1"));
        assert!(!is_disk("dm-0"));
    }

    #[test]
    fn a_partition_belongs_to_the_disk_whose_name_begins_it() {
        assert!(is_partition("sda", "sda1"));
        assert!(is_partition("sda", "sda32"));
        assert!(is_partition("mmcblk0", "mmcblk0p1"));
        assert!(!is_partition("sda", "sdab"));
        assert!(!is_partition("sda", "sda"));
        assert!(!is_partition("sda", "sdb1"));
    }

    #[test]
    fn the_options_of_a_mount_go_back_where_they_came_from() {
        let (flags, told) = flags_of("rw,nosuid,nodev,noexec,relatime,seclabel,uid=1023,gid=1023");
        assert_eq!(flags & libc::MS_RDONLY, 0);
        assert_ne!(flags & libc::MS_NOSUID, 0);
        assert_ne!(flags & libc::MS_NODEV, 0);
        assert_ne!(flags & libc::MS_NOEXEC, 0);
        assert_ne!(flags & libc::MS_RELATIME, 0);
        assert_eq!(told, "uid=1023,gid=1023");
        let (flags, told) = flags_of("ro,noatime");
        assert_ne!(flags & libc::MS_RDONLY, 0);
        assert_ne!(flags & libc::MS_NOATIME, 0);
        assert_eq!(told, "");
    }
}
