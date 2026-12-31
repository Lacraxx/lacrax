//! Copying a folder whole. A link inside of it leads, in the copy, to the copy.

use super::relative_path;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Condvar, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    thread,
};

/// How many go through it at once. Almost all of it is waiting for the disk.
const HANDS: usize = 16;

/// What a disk gives to a file, however small it is.
const BLOCK: u64 = 4096;

/// The folders to go through, and how many are being looked at, which may bring more.
#[derive(Default)]
struct Left {
    folders: Vec<PathBuf>,
    busy: usize,
    failed: Option<io::Error>,
}

/// Goes through a folder and those in it. `visit` gives the ones that it finds in each.
fn walk(first: &Path, visit: impl Fn(&Path) -> io::Result<Vec<PathBuf>> + Sync) -> io::Result<()> {
    let left = Mutex::new(Left { folders: vec![first.to_owned()], ..Default::default() });
    let more = Condvar::new();
    let lock = || left.lock().unwrap_or_else(PoisonError::into_inner);
    let next = || {
        let mut all = lock();
        loop {
            if all.failed.is_some() {
                return None;
            }
            if let Some(folder) = all.folders.pop() {
                all.busy += 1;
                return Some(folder);
            }
            if all.busy == 0 {
                return None;
            }
            all = more.wait(all).unwrap_or_else(PoisonError::into_inner);
        }
    };
    let work = || {
        while let Some(folder) = next() {
            let found = visit(&folder);
            let mut all = lock();
            all.busy -= 1;
            match found {
                Ok(new) => all.folders.extend(new),
                Err(e) => all.failed = Some(e),
            }
            drop(all);
            more.notify_all();
        }
    };
    thread::scope(|s| (0..HANDS).for_each(|_| drop(s.spawn(work))));
    let failed = lock().failed.take();
    failed.map_or(Ok(()), Err)
}

/// What it takes on the disk. What a link leads to is not in it.
pub(crate) fn weight(folder: &Path) -> io::Result<u64> {
    let total = AtomicU64::new(0);
    walk(folder, |folder| {
        let mut inside = Vec::new();
        for x in fs::read_dir(folder)? {
            let x = x?;
            let kind = x.file_type()?;
            if kind.is_dir() {
                inside.push(x.path());
            } else if kind.is_file() {
                let size = x.metadata()?.len().next_multiple_of(BLOCK);
                total.fetch_add(size, Ordering::Relaxed);
            }
        }
        Ok(inside)
    })?;
    Ok(total.into_inner())
}

/// What is in `inside`, a path of `from`, to its place in `to`. With a no of `goes_on`, it stops.
pub(crate) fn copy_whole(
    from: &Path,
    to: &Path,
    inside: &str,
    goes_on: impl Fn() -> bool + Sync,
) -> io::Result<()> {
    // Whoever made a link may have called the folder by its other name.
    let names = [Some(from.to_owned()), from.canonicalize().ok()];
    let names: Vec<_> = names.into_iter().flatten().map(|p| plain(&p)).collect();
    walk(&from.join(inside), |folder| {
        if !goes_on() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let there = to.join(folder.strip_prefix(from).map_err(io::Error::other)?);
        fs::create_dir_all(&there)?;
        let mut folders = Vec::new();
        for x in fs::read_dir(folder)? {
            let x = x?;
            let (path, copy, kind) = (x.path(), there.join(x.file_name()), x.file_type()?);
            if kind.is_dir() {
                folders.push(path);
            } else if kind.is_symlink() && copy.symlink_metadata().is_err() {
                let leads = led(&names, to, folder, &fs::read_link(&path)?);
                link(&leads, &copy, path.is_dir())?;
            } else if kind.is_file() {
                fs::copy(&path, &copy)?;
            }
        }
        Ok(folders)
    })
}

/// Without the start that Windows gives to some paths, which not everybody takes.
fn plain(path: &Path) -> String {
    let path = path.to_string_lossy();
    path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
}

/// Where a link that is in `folder` has to lead from the copy.
fn led(names: &[String], to: &Path, folder: &Path, leads: &Path) -> PathBuf {
    let leads = PathBuf::from(plain(leads));
    // Of its path only, without asking the disk: it may lead to something that is not there yet.
    let mut whole = PathBuf::new();
    for part in folder.join(&leads).components() {
        match part {
            std::path::Component::ParentDir => drop(whole.pop()),
            std::path::Component::CurDir => {}
            part => whole.push(part),
        }
    }
    let text = whole.to_string_lossy();
    let unknown = relative_path("", &text);
    let inside = names.iter().map(|name| relative_path(name, &text)).find(|p| *p != unknown);
    match inside {
        // From its new place, the same steps get to the same thing.
        Some(_) if leads.is_relative() => leads,
        Some(inside) => to.join(inside),
        None => whole,
    }
}

#[cfg(unix)]
fn link(leads: &Path, at: &Path, _is_folder: bool) -> io::Result<()> {
    std::os::unix::fs::symlink(leads, at)
}

/// A file is copied: Windows asks for a permission to make a link to one.
#[cfg(windows)]
fn link(leads: &Path, at: &Path, is_folder: bool) -> io::Result<()> {
    let leads = std::path::absolute(at.parent().unwrap_or(at).join(leads))?;
    match (is_folder, leads.exists()) {
        (false, true) => fs::copy(&leads, at).map(drop),
        // One that leads nowhere is of a folder that somebody took away.
        _ => link_folder(&leads, at),
    }
}

/// As npm and pnpm make them, which anybody can: the standard library has none of this kind.
#[cfg(windows)]
fn link_folder(leads: &Path, at: &Path) -> io::Result<()> {
    use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle};
    use windows::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT},
        System::{IO::DeviceIoControl, Ioctl::FSCTL_SET_REPARSE_POINT},
    };
    const MOUNT_POINT: u32 = 0xA000_0003;
    let shown: Vec<u16> = leads.as_os_str().encode_wide().collect();
    let real: Vec<u16> = r"\??\".encode_utf16().chain(shown.iter().copied()).collect();
    // Two names, each with a zero at its end, after where each one begins and how long it is.
    let long = |name: &[u16]| (name.len() * 2) as u16;
    let places = [0, long(&real), long(&real) + 2, long(&shown)];
    let names: Vec<u16> = [&real[..], &[0], &shown, &[0]].concat();
    let units = [&places[..], &names].concat();
    let mut data = MOUNT_POINT.to_le_bytes().to_vec();
    data.extend(u32::from(long(&units)).to_le_bytes());
    data.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
    fs::create_dir(at)?;
    let flags = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
    let folder = fs::OpenOptions::new().write(true).custom_flags(flags.0).open(at)?;
    let mut nothing = 0;
    // SAFETY: the folder is open and `data` is alive until it ends. It writes only `nothing`.
    unsafe {
        DeviceIoControl(
            HANDLE(folder.as_raw_handle()),
            FSCTL_SET_REPARSE_POINT,
            Some(data.as_ptr().cast()),
            data.len() as u32,
            None,
            0,
            Some(&mut nothing),
            None,
        )
    }
    .map_err(io::Error::from)
}

/// What is left on the disk where a folder is. Nothing: the system does not say it.
#[cfg(windows)]
pub(crate) fn free_room(folder: &Path) -> Option<u64> {
    use windows::{Win32::Storage::FileSystem::GetDiskFreeSpaceExW, core::HSTRING};
    let mut free = 0;
    // SAFETY: the path is alive until it ends, and it writes only `free`.
    let asked = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut free), None, None) };
    asked.is_ok().then_some(free)
}

#[cfg(unix)]
pub(crate) fn free_room(folder: &Path) -> Option<u64> {
    use std::{ffi::CString, mem::MaybeUninit, os::unix::ffi::OsStrExt};
    let path = CString::new(folder.as_os_str().as_bytes()).ok()?;
    let mut about = MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: the path ends in a zero, and `about` is read only if the system filled it.
    let about = unsafe {
        if libc::statvfs(path.as_ptr(), about.as_mut_ptr()) != 0 {
            return None;
        }
        about.assume_init()
    };
    // Each system counts them with numbers of another size.
    Some((about.f_bavail as f64 * about.f_frsize as f64) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::{TestFolder, system::link_folder as make_link};

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap_or("nothing".into())
    }

    #[test]
    fn in_the_copy_a_link_leads_to_the_copy_and_never_back_to_the_folder() {
        let place = TestFolder::new();
        let (shop, copy) = (place.join("shop"), place.join("copy"));
        write(&shop.join("packages/cart/index.js"), "of the folder");
        write(&copy.join("packages/cart/index.js"), "of the copy");
        write(&place.join("ana/index.js"), "of Ana");
        write(&shop.join("node_modules/.store/left/index.js"), "left");
        write(&shop.join("node_modules/@ana/.keep"), "");
        // Step by step: the terminal of Windows takes a "/" for one of its options.
        let at = |path: &str| path.split('/').fold(shop.clone(), |all, part| all.join(part));
        make_link(&at("node_modules/@ana/cart"), &at("packages/cart"));
        make_link(&at("node_modules/left"), &at("node_modules/.store/left"));
        make_link(&at("node_modules/ana"), &place.join("ana"));
        copy_whole(&shop, &copy, "node_modules", || true).unwrap();
        let of = |path: &str| read(&copy.join("node_modules").join(path));
        assert_eq!(of("@ana/cart/index.js"), "of the copy");
        assert_eq!(of("ana/index.js"), "of Ana", "what is out of the folder stays there");
        // What is done in one is not in the other, also through a link.
        write(&copy.join("node_modules/left/index.js"), "changed");
        assert_eq!(of(".store/left/index.js"), "changed");
        assert_eq!(read(&shop.join("node_modules/left/index.js")), "left");
        fs::remove_dir_all(copy.join("node_modules")).unwrap();
        assert_eq!(read(&shop.join("packages/cart/index.js")), "of the folder");
        assert_eq!(read(&copy.join("packages/cart/index.js")), "of the copy");
    }

    #[test]
    fn a_link_by_its_steps_is_the_same_only_if_it_stays_inside() {
        let names = ["/work/shop".to_owned()];
        let of = |leads: &str| {
            let folder = Path::new("/work/shop/node_modules/@ana");
            let led = led(&names, Path::new("/home/copy"), folder, Path::new(leads));
            led.to_string_lossy().replace('\\', "/")
        };
        assert_eq!(of("../../packages/cart"), "../../packages/cart");
        assert_eq!(of("../../../other"), "/work/other");
        #[cfg(unix)]
        assert_eq!(of("/work/shop/packages/cart"), "/home/copy/packages/cart");
    }

    #[test]
    fn it_stops_halfway_when_nobody_wants_it_any_more() {
        let place = TestFolder::new();
        write(&place.join("shop/node_modules/a/index.js"), "a");
        let copy = place.join("copy");
        let stopped = copy_whole(&place.join("shop"), &copy, "node_modules", || false);
        assert!(stopped.is_err() && !copy.join("node_modules").exists());
    }

    #[test]
    fn a_folder_weighs_what_it_takes_on_the_disk() {
        let place = TestFolder::new();
        write(&place.join("a.js"), "a");
        write(&place.join("deep/b.js"), &"b".repeat(5000));
        assert_eq!(weight(&place).unwrap(), 3 * BLOCK);
        assert!(free_room(&place).is_some_and(|free| free > 0));
        assert!(weight(&place.join("nowhere")).is_err());
    }
}
