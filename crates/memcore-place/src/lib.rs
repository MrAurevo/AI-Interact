//! Places on a computer without drive letters: the one rule that says whether a path is on a disk of this PC, and where the
//! data of the app is. The app, its core and the relay all ask here, so they can never disagree.
//!
//! Windows has its own rules (drive letters), next to the code that uses them: nothing here is built there.

#![cfg(not(windows))]

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

/// Links followed in one path before it is refused.
const MAX_LINKS: usize = 40;

/// Opens a link itself, never what it points to, and never waits for the other end of a pipe.
#[cfg(unix)]
pub const OPEN_ITSELF: i32 = libc::O_NOFOLLOW | libc::O_NONBLOCK;
/// What the system answers when `OPEN_ITSELF` meets a link.
#[cfg(unix)]
pub const IS_A_LINK: i32 = libc::ELOOP;

// ---------------------------------------------------------------- the data of the app

/// `AIINTERACT_DATA`, else `$XDG_DATA_HOME/ai-interact`, else `~/.local/share/ai-interact`.
pub fn data_dir() -> Option<PathBuf> {
    data_dir_from(|k| std::env::var_os(k))
}

fn data_dir_from(get: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let dir = |k: &str| get(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    dir("AIINTERACT_DATA").or_else(|| user_data_from(&dir).map(|d| d.join("ai-interact")))
}

/// Where the programs of this user keep their data.
pub fn user_data() -> Option<PathBuf> {
    user_data_from(&|k| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from))
}

/// The XDG rules ignore a relative folder.
fn user_data_from(dir: &dyn Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    dir("XDG_DATA_HOME").filter(|d| d.is_absolute()).or_else(|| dir("HOME").map(|h| h.join(".local").join("share")))
}

/// Where the programs of this user keep their settings.
pub fn user_config() -> Option<PathBuf> {
    let dir = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    dir("XDG_CONFIG_HOME").filter(|d| d.is_absolute()).or_else(|| dir("HOME").map(|h| h.join(".config")))
}

// ---------------------------------------------------------------- disks of this PC

/// Kinds of mounts that lead to another computer (or wait for one: `autofs` mounts on the first look).
const NETWORK: [&str; 22] = [
    "nfs", "nfs4", "cifs", "smb2", "smb3", "smbfs", "ncpfs", "afs", "ceph", "coda", "9p", "virtiofs", "vboxsf", "davfs", "davfs2", "glusterfs", "gfs2",
    "lustre", "ocfs2", "beegfs", "pvfs2", "autofs",
];
/// Programs that show a folder may read it from anywhere (sshfs, rclone, gvfs): only these ones read a disk of this PC.
const LOCAL_FUSE: [&str; 6] = ["fuse.ntfs-3g", "fuse.ntfs", "fuse.exfat", "fuse.gocryptfs", "fuse.cryfs", "fuse.mergerfs"];

fn kind_is_local(kind: &str) -> bool {
    !NETWORK.contains(&kind) && (kind != "fuse" && !kind.starts_with("fuse.") || LOCAL_FUSE.contains(&kind))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// A path of a disk of this PC, but nothing is there.
    Missing,
    /// There, but it cannot be read.
    Unreadable,
    /// Not an absolute path, or it leads to another computer.
    Refused,
}

/// What is mounted where.
#[derive(Debug, Clone, Default)]
pub struct Mounts(Vec<(PathBuf, String)>);

impl Mounts {
    /// Empty when the system does not say: then no place counts as local.
    pub fn now() -> Mounts {
        Mounts::parse(&std::fs::read("/proc/self/mounts").unwrap_or_default())
    }

    /// One mount per line: device, folder, kind, and more.
    #[cfg(unix)]
    pub fn parse(table: &[u8]) -> Mounts {
        use std::os::unix::ffi::OsStringExt;
        let line = |l: &[u8]| {
            let mut words = l.split(|b| *b == b' ').skip(1);
            let (at, kind) = (words.next()?, words.next()?);
            Some((PathBuf::from(OsString::from_vec(unescape(at))), String::from_utf8_lossy(kind).into_owned()))
        };
        Mounts(table.split(|b| *b == b'\n').filter_map(line).collect())
    }

    #[cfg(not(unix))]
    pub fn parse(_table: &[u8]) -> Mounts {
        Mounts::default()
    }

    /// The disk of this folder, `path` being free of links and of `..`. A mount hides the ones before it at the same place.
    fn holds_local(&self, path: &Path) -> bool {
        let of = self.0.iter().filter(|(at, _)| path.starts_with(at));
        of.max_by_key(|(at, _)| at.components().count()).is_some_and(|(_, kind)| kind_is_local(kind))
    }

    /// Follows the path one name at a time. The disk is known before anything on it is looked at: a place on the network is
    /// never touched, whatever leads there. Gives the real path, and why it stopped before the end, if it did.
    fn walk(&self, path: &Path) -> Result<(PathBuf, Option<Refusal>), Refusal> {
        if !path.is_absolute() || path.as_os_str().as_encoded_bytes().contains(&0) {
            return Err(Refusal::Refused);
        }
        let mut left: Vec<OsString> = names(path);
        let mut at = PathBuf::from("/");
        let (mut links, mut stopped) = (0, None);
        while let Some(name) = left.pop() {
            if name == ".." {
                at.pop();
                continue;
            }
            let next = at.join(&name);
            if !self.holds_local(&next) {
                return Err(Refusal::Refused);
            }
            if stopped.is_none() {
                match std::fs::symlink_metadata(&next) {
                    Ok(m) if m.file_type().is_symlink() => {
                        links += 1;
                        if links > MAX_LINKS {
                            return Err(Refusal::Refused);
                        }
                        let to = std::fs::read_link(&next).map_err(|_| Refusal::Unreadable)?;
                        if to.is_absolute() {
                            at = PathBuf::from("/");
                        }
                        left.extend(names(&to));
                        continue;
                    }
                    Ok(_) => {}
                    Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory) => stopped = Some(Refusal::Missing),
                    Err(_) => stopped = Some(Refusal::Unreadable),
                }
            }
            at = next;
        }
        if self.holds_local(&at) { Ok((at, stopped)) } else { Err(Refusal::Refused) }
    }

    /// An absolute path on a disk of this PC, all its links included. It may not exist.
    pub fn is_local(&self, path: &Path) -> bool {
        self.walk(path).is_ok()
    }

    /// The real path, links resolved, of something that exists on a disk of this PC.
    pub fn resolve(&self, path: &Path) -> Result<PathBuf, Refusal> {
        match self.walk(path)? {
            (real, None) => Ok(real),
            (_, Some(why)) => Err(why),
        }
    }

    /// Disks the user plugged in, where the desktops show them (`/run/media/<user>/<disk>`, `/media/<user>/<disk>`).
    pub fn plugged_in(&self) -> Vec<PathBuf> {
        let shown = |at: &Path| at.starts_with("/run/media") && at.components().count() == 5 || at.starts_with("/media") && at.components().count() == 4;
        let mut out: Vec<PathBuf> = self.0.iter().filter(|(at, _)| shown(at) && self.holds_local(at)).map(|(at, _)| at.clone()).collect();
        out.sort();
        out.dedup();
        out
    }
}

/// The names of a path, last one first.
fn names(p: &Path) -> Vec<OsString> {
    let mut out: Vec<OsString> = p
        .components()
        .filter_map(|c| match c {
            Component::Normal(n) => Some(n.to_os_string()),
            Component::ParentDir => Some("..".into()),
            _ => None,
        })
        .collect();
    out.reverse();
    out
}

/// `\040` is a space: the table writes the special characters of a name as three octal digits.
fn unescape(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let code = s.get(i + 1..i + 4).filter(|d| s[i] == b'\\' && d.iter().all(|c| (b'0'..=b'7').contains(c)));
        match code {
            Some(d) => {
                out.push(d.iter().fold(0u32, |n, c| n * 8 + u32::from(c - b'0')) as u8);
                i += 4;
            }
            None => {
                out.push(s[i]);
                i += 1;
            }
        }
    }
    out
}

/// [`Mounts::is_local`], now.
pub fn is_local(path: &Path) -> bool {
    path.is_absolute() && Mounts::now().is_local(path)
}

/// [`Mounts::resolve`], now.
pub fn resolve(path: &Path) -> Result<PathBuf, Refusal> {
    Mounts::now().resolve(path)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn env(pairs: &'static [(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v))
    }

    #[test]
    fn the_data_folder_follows_the_rules_of_the_desktop() {
        let dir = |p| data_dir_from(env(p));
        assert_eq!(dir(&[("HOME", "/home/u")]), Some("/home/u/.local/share/ai-interact".into()));
        assert_eq!(dir(&[("HOME", "/home/u"), ("XDG_DATA_HOME", "/data")]), Some("/data/ai-interact".into()));
        assert_eq!(dir(&[("HOME", "/home/u"), ("XDG_DATA_HOME", "data")]), Some("/home/u/.local/share/ai-interact".into()), "relative: ignored");
        assert_eq!(dir(&[("HOME", "/home/u"), ("XDG_DATA_HOME", "/data"), ("AIINTERACT_DATA", "/mine")]), Some("/mine".into()));
        assert_eq!(dir(&[("HOME", "/home/u"), ("AIINTERACT_DATA", "")]), Some("/home/u/.local/share/ai-interact".into()), "empty: not set");
        assert_eq!(dir(&[]), None);
    }

    /// A table with a real folder of the test on "the network".
    fn table(net: &Path, kind: &str) -> Mounts {
        Mounts::parse(format!("/dev/x / btrfs rw 0 0\nserver:/x {} {kind} rw 0 0\n", net.display()).as_bytes())
    }

    fn bench() -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("work/app")).unwrap();
        std::fs::create_dir_all(root.join("nas/share")).unwrap();
        (d, root)
    }

    #[test]
    fn only_absolute_paths_of_a_disk_of_this_pc() {
        let (_d, root) = bench();
        let m = table(&root.join("nas"), "nfs4");
        assert_eq!(m.resolve(&root.join("work/app")), Ok(root.join("work/app")));
        assert!(m.is_local(&root.join("work/not there/yet")) && m.is_local(Path::new("/")));
        assert_eq!(m.resolve(&root.join("work/nope")), Err(Refusal::Missing));
        assert!(m.is_local(&root.join("nas-notes")), "a name that only starts the same");
        for p in ["", "work", "./work", "~/work", r"D:\work", r"\\server\share"] {
            assert_eq!(m.resolve(Path::new(p)), Err(Refusal::Refused), "{p}");
        }
        for p in ["nas", "nas/share", "nas/nope", "work/../nas/share", "work/nope/../../nas"] {
            assert_eq!(m.resolve(&root.join(p)), Err(Refusal::Refused), "{p}");
            assert!(!m.is_local(&root.join(p)), "{p}");
        }
        assert!(!Mounts::default().is_local(Path::new("/")), "nothing known: nothing is local");
    }

    #[test]
    fn a_link_is_judged_by_where_it_leads() {
        let (_d, root) = bench();
        let m = table(&root.join("nas"), "cifs");
        symlink(root.join("nas/share"), root.join("work/abs")).unwrap();
        symlink("../nas", root.join("work/rel")).unwrap();
        symlink("abs", root.join("work/twice")).unwrap();
        symlink("app", root.join("work/good")).unwrap();
        symlink("loop", root.join("work/loop")).unwrap();
        for p in ["work/abs", "work/abs/x", "work/rel/share", "work/twice", "work/loop", "work/loop/x"] {
            assert_eq!(m.resolve(&root.join(p)), Err(Refusal::Refused), "{p}");
        }
        assert_eq!(m.resolve(&root.join("work/good")), Ok(root.join("work/app")));
        assert_eq!(m.resolve(&root.join("work/good/../good")), Ok(root.join("work/app")));
    }

    #[test]
    fn the_kind_of_mount_decides() {
        let (_d, root) = bench();
        let nas = root.join("nas");
        for kind in ["nfs", "nfs4", "cifs", "smb3", "9p", "autofs", "fuse", "fuse.sshfs", "fuse.rclone", "fuse.gvfsd-fuse", "fuse.unheard-of"] {
            assert!(!table(&nas, kind).is_local(&nas), "{kind}");
        }
        for kind in ["ext4", "btrfs", "xfs", "tmpfs", "vfat", "exfat", "ntfs3", "fuseblk", "fuse.ntfs-3g", "fuse.gocryptfs"] {
            assert!(table(&nas, kind).is_local(&nas), "{kind}");
        }
    }

    #[test]
    fn names_with_spaces_and_mounts_on_top_of_each_other() {
        let m = Mounts::parse(b"/dev/a / ext4 rw\nx:/ /run/media/u/My\\040Disk nfs rw\nauto /auto autofs rw\n/dev/b /auto ext4 rw\n/dev/c /run/media/u/USB vfat rw\nhalf\n");
        assert!(!m.is_local(Path::new("/run/media/u/My Disk/x")));
        assert!(m.is_local(Path::new("/auto/x")), "the last mount hides the first one");
        assert_eq!(m.plugged_in(), [PathBuf::from("/run/media/u/USB")], "never one of the network");
    }

    #[test]
    fn this_computer_has_a_local_disk() {
        let (_d, root) = bench();
        assert!(is_local(&root) && resolve(&root) == Ok(root.clone()));
    }
}
