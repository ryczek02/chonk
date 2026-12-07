use std::path::{Path, PathBuf};

pub fn fmt_size(b: u64) -> String {
    const U: [&str; 6] = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < U.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} B")
    } else if v >= 100.0 {
        format!("{v:.0} {}", U[i])
    } else {
        format!("{v:.1} {}", U[i])
    }
}

pub fn fmt_count(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Show the item in Finder / Explorer / the default file manager.
pub fn reveal(path: &Path) {
    use std::process::Command;
    #[cfg(target_os = "macos")]
    let r = Command::new("open").arg("-R").arg(path).spawn();
    #[cfg(windows)]
    let r = {
        let mut arg = std::ffi::OsString::from("/select,");
        arg.push(path);
        Command::new("explorer").arg(arg).spawn()
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = Command::new("xdg-open")
        .arg(if path.is_dir() { path } else { path.parent().unwrap_or(path) })
        .spawn();
    let _ = r;
}

/// True if some unreadable folders are inside the home folder. On macOS that
/// usually means chonk has no Full Disk Access.
pub fn needs_full_disk_access(unreadable: &[PathBuf]) -> bool {
    match std::env::var_os("HOME") {
        Some(home) => unreadable.iter().any(|p| p.starts_with(&home)),
        None => false,
    }
}

/// Open System Settings at Privacy & Security > Full Disk Access.
pub fn open_full_disk_access() {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles")
        .spawn();
}

pub struct Disk {
    pub name: String,
    pub mount: PathBuf,
    pub total: u64,
    pub free: u64,
}

pub fn list_disks() -> Vec<Disk> {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else {
        return Vec::new();
    };
    let mut out: Vec<Disk> = Vec::new();
    for d in disks.iter() {
        let mount = d.mount_point().to_path_buf();
        let m = mount.to_string_lossy();
        let fs = d.file_system().to_string_lossy().to_lowercase();
        if d.total_space() == 0 || ["tmpfs", "devtmpfs", "overlay", "squashfs", "proc", "sysfs"].contains(&fs.as_str()) {
            continue;
        }
        if cfg!(target_os = "macos") && m.starts_with("/System/Volumes/") && m != "/System/Volumes/Data" {
            continue;
        }
        if cfg!(target_os = "linux")
            && (m.starts_with("/snap/") || m.starts_with("/boot") || m.starts_with("/run/") || m.starts_with("/var/lib/docker"))
        {
            continue;
        }
        if out.iter().any(|o| o.mount == mount) {
            continue;
        }
        let name = d.name().to_string_lossy().into_owned();
        out.push(Disk {
            name,
            mount,
            total: d.total_space(),
            free: d.available_space(),
        });
    }
    out.sort_by(|a, b| a.mount.cmp(&b.mount));
    out
}

/// True when this program runs from a macOS app bundle (`chonk.app/Contents/MacOS/chonk`).
pub fn in_macos_bundle() -> bool {
    cfg!(target_os = "macos")
        && std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.ends_with("Contents/MacOS")))
            .unwrap_or(false)
}

/// A tiny treemap made of four blocks, drawn in code so no image file is needed.
pub fn icon() -> eframe::egui::IconData {
    const S: usize = 64;
    let mut rgba = vec![0u8; S * S * 4];
    let blocks: [(usize, usize, usize, usize, [u8; 3]); 4] = [
        (2, 2, 38, 62, [74, 129, 214]),
        (40, 2, 62, 30, [235, 176, 66]),
        (40, 32, 62, 46, [92, 196, 140]),
        (40, 48, 62, 62, [214, 92, 120]),
    ];
    for (x0, y0, x1, y1, c) in blocks {
        for y in y0..y1 {
            for x in x0..x1 {
                let i = (y * S + x) * 4;
                let light = 1.15 - 0.35 * ((x - x0) + (y - y0)) as f32 / ((x1 - x0) + (y1 - y0)) as f32;
                for k in 0..3 {
                    rgba[i + k] = (c[k] as f32 * light).min(255.0) as u8;
                }
                rgba[i + 3] = 255;
            }
        }
    }
    eframe::egui::IconData {
        rgba,
        width: S as u32,
        height: S as u32,
    }
}
