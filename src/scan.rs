//! Parallel directory walker. Worker threads read folders and send
//! batches of entries to the UI thread over a channel.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;

/// One item found inside a folder.
pub struct Entry {
    pub name: Box<str>,
    pub size: u64,
    pub is_dir: bool,
}

pub enum Msg {
    /// All entries of folder `dir`. They get the ids `first_id..first_id + entries.len()`.
    Dir {
        dir: u32,
        first_id: u32,
        entries: Vec<Entry>,
    },
    /// A folder could not be read (no permission, gone, ...).
    Error(PathBuf),
    Done,
}

/// Dropping the handle stops the scan.
pub struct ScanHandle {
    pub rx: Receiver<Msg>,
    cancel: Arc<AtomicBool>,
}

impl Drop for ScanHandle {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

type Job = (u32, PathBuf);

struct Shared {
    /// Pending folders and how many workers are busy right now.
    queue: Mutex<(Vec<Job>, usize)>,
    cv: Condvar,
    cancel: Arc<AtomicBool>,
    next_id: AtomicU32,
    tx: Sender<Msg>,
    #[allow(dead_code)]
    root: PathBuf,
    #[cfg(target_os = "linux")]
    root_dev: u64,
    #[cfg(unix)]
    seen_inodes: Mutex<std::collections::HashSet<(u64, u64)>>,
}

/// Start scanning `root`. Node 0 is the root, so ids start at 1.
pub fn start(root: PathBuf) -> ScanHandle {
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));

    #[cfg(target_os = "linux")]
    let root_dev = {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(&root).map(|m| m.dev()).unwrap_or(0)
    };

    let shared = Arc::new(Shared {
        queue: Mutex::new((vec![(0, root.clone())], 0)),
        cv: Condvar::new(),
        cancel: cancel.clone(),
        next_id: AtomicU32::new(1),
        tx,
        root,
        #[cfg(target_os = "linux")]
        root_dev,
        #[cfg(unix)]
        seen_inodes: Mutex::new(Default::default()),
    });

    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(4, 16);

    thread::spawn(move || {
        thread::scope(|s| {
            for _ in 0..threads {
                let shared = &shared;
                s.spawn(move || worker(shared));
            }
        });
        let _ = shared.tx.send(Msg::Done);
    });

    ScanHandle { rx, cancel }
}

fn worker(sh: &Shared) {
    while let Some((id, path)) = pop(sh) {
        let jobs = read_folder(sh, id, &path);
        finish(sh, jobs);
    }
}

fn pop(sh: &Shared) -> Option<Job> {
    let mut q = sh.queue.lock().unwrap();
    loop {
        if sh.cancel.load(Ordering::Relaxed) {
            sh.cv.notify_all();
            return None;
        }
        if let Some(job) = q.0.pop() {
            q.1 += 1;
            return Some(job);
        }
        if q.1 == 0 {
            sh.cv.notify_all();
            return None;
        }
        q = sh.cv.wait_timeout(q, Duration::from_millis(100)).unwrap().0;
    }
}

fn finish(sh: &Shared, jobs: Vec<Job>) {
    let mut q = sh.queue.lock().unwrap();
    q.1 -= 1;
    let n = jobs.len();
    q.0.extend(jobs);
    if n > 1 || (q.1 == 0 && q.0.is_empty()) {
        sh.cv.notify_all();
    } else if n == 1 {
        sh.cv.notify_one();
    }
}

fn read_folder(sh: &Shared, id: u32, path: &Path) -> Vec<Job> {
    let Ok(rd) = fs::read_dir(path) else {
        let _ = sh.tx.send(Msg::Error(path.to_path_buf()));
        return Vec::new();
    };

    let mut entries = Vec::new();
    let mut sub = Vec::new();

    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        let name: Box<str> = e.file_name().to_string_lossy().into();
        if ft.is_dir() {
            let p = e.path();
            if skip_dir(sh, &p, &e) {
                continue;
            }
            sub.push((entries.len() as u32, p));
            entries.push(Entry {
                name,
                size: 0,
                is_dir: true,
            });
        } else {
            // Symlinks take no real space, and following them double counts.
            let size = if ft.is_symlink() {
                0
            } else {
                e.metadata().map(|m| file_size(sh, &m)).unwrap_or(0)
            };
            entries.push(Entry { name, size, is_dir: false });
        }
    }

    let first_id = sh.next_id.fetch_add(entries.len() as u32, Ordering::Relaxed);
    let jobs = sub.into_iter().map(|(i, p)| (first_id + i, p)).collect();
    let _ = sh.tx.send(Msg::Dir {
        dir: id,
        first_id,
        entries,
    });
    jobs
}

#[allow(unused_variables)]
fn skip_dir(sh: &Shared, p: &Path, e: &fs::DirEntry) -> bool {
    // Linux: stay on one file system (skips /proc, /sys, other mounts).
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(m) = e.metadata()
            && m.dev() != sh.root_dev
        {
            return true;
        }
    }
    // macOS: "/" reaches the data volume and other disks through these.
    #[cfg(target_os = "macos")]
    {
        if sh.root == Path::new("/") {
            const SKIP: [&str; 3] = ["/System/Volumes", "/Volumes", "/dev"];
            if SKIP.iter().any(|s| p == Path::new(s)) {
                return true;
            }
        }
    }
    false
}

/// Real space used on disk. On Unix this uses allocated blocks, so sparse
/// files (VM images, Docker.raw) show their true cost. Hard links count once.
fn file_size(sh: &Shared, m: &fs::Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if m.nlink() > 1 && !sh.seen_inodes.lock().unwrap().insert((m.dev(), m.ino())) {
            return 0;
        }
        m.blocks() * 512
    }
    #[cfg(not(unix))]
    {
        let _ = sh;
        m.len()
    }
}
