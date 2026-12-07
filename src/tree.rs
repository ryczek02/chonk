//! The scanned file tree. Lives on the UI thread and grows as batches
//! arrive from the scanner. A folder's children always have contiguous ids.

use crate::scan::Msg;
use std::path::PathBuf;

pub const NONE: u32 = u32::MAX;

pub struct Node {
    pub name: Box<str>,
    pub size: u64,
    pub files: u32,
    pub parent: u32,
    pub first: u32,
    pub count: u32,
    pub is_dir: bool,
}

impl Node {
    fn blank() -> Self {
        Node {
            name: "".into(),
            size: 0,
            files: 0,
            parent: NONE,
            first: 0,
            count: 0,
            is_dir: false,
        }
    }
}

pub struct Tree {
    pub nodes: Vec<Node>,
    pub root_path: PathBuf,
    /// Bumped on every change, so the view knows when to lay out again.
    pub version: u64,
    pub dirs: u64,
    /// Folders that could not be read.
    pub unreadable: Vec<PathBuf>,
    /// The folder of the newest batch, shown while the scan runs.
    pub last_dir: u32,
}

impl Tree {
    pub fn new(root_path: PathBuf) -> Self {
        let mut root = Node::blank();
        root.name = root_path.to_string_lossy().into();
        root.is_dir = true;
        Tree {
            nodes: vec![root],
            root_path,
            version: 0,
            dirs: 0,
            unreadable: Vec::new(),
            last_dir: 0,
        }
    }

    pub fn total_files(&self) -> u32 {
        self.nodes[0].files
    }

    pub fn children(&self, id: u32) -> std::ops::Range<u32> {
        let n = &self.nodes[id as usize];
        n.first..n.first + n.count
    }

    pub fn apply(&mut self, msg: Msg) {
        match msg {
            Msg::Dir { dir, first_id, entries } => {
                let end = first_id as usize + entries.len();
                if self.nodes.len() < end {
                    self.nodes.resize_with(end, Node::blank);
                }
                let (mut add, mut files) = (0u64, 0u32);
                for (i, e) in entries.into_iter().enumerate() {
                    add += e.size;
                    files += !e.is_dir as u32;
                    let n = &mut self.nodes[first_id as usize + i];
                    n.name = e.name;
                    n.size = e.size;
                    n.files = !e.is_dir as u32;
                    n.parent = dir;
                    n.is_dir = e.is_dir;
                }
                let d = &mut self.nodes[dir as usize];
                d.first = first_id;
                d.count = (end - first_id as usize) as u32;
                self.dirs += 1;
                self.last_dir = dir;

                let mut cur = dir;
                while cur != NONE {
                    let n = &mut self.nodes[cur as usize];
                    n.size += add;
                    n.files += files;
                    cur = n.parent;
                }
                self.version += 1;
            }
            Msg::Error(p) => self.unreadable.push(p),
            Msg::Done => {}
        }
    }

    pub fn path(&self, mut id: u32) -> PathBuf {
        let mut parts = Vec::new();
        while id != 0 && id != NONE {
            let n = &self.nodes[id as usize];
            parts.push(&*n.name);
            id = n.parent;
        }
        let mut p = self.root_path.clone();
        for part in parts.iter().rev() {
            p.push(part);
        }
        p
    }

    /// Ids from the root down to `id`, both included.
    pub fn ancestry(&self, mut id: u32) -> Vec<u32> {
        let mut v = Vec::new();
        while id != NONE {
            v.push(id);
            id = self.nodes[id as usize].parent;
        }
        v.reverse();
        v
    }

    /// Children with size > 0, biggest first.
    pub fn sorted_children(&self, id: u32) -> Vec<u32> {
        let mut v: Vec<u32> = self.children(id).filter(|&c| self.nodes[c as usize].size > 0).collect();
        v.sort_unstable_by(|a, b| self.nodes[*b as usize].size.cmp(&self.nodes[*a as usize].size));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan;
    use std::fs;

    #[test]
    fn scan_builds_correct_tree() {
        let root = std::env::temp_dir().join(format!("chonk-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("a/b")).unwrap();
        fs::create_dir_all(root.join("c")).unwrap();
        fs::write(root.join("a/one.bin"), vec![1u8; 100_000]).unwrap();
        fs::write(root.join("a/b/two.bin"), vec![1u8; 300_000]).unwrap();
        fs::write(root.join("c/three.bin"), vec![1u8; 50_000]).unwrap();

        let h = scan::start(root.clone());
        let mut tree = Tree::new(root.clone());
        loop {
            match h.rx.recv().unwrap() {
                Msg::Done => break,
                m => tree.apply(m),
            }
        }
        assert_eq!(tree.total_files(), 3);
        assert_eq!(tree.dirs, 4);
        let kids = tree.sorted_children(0);
        assert_eq!(&*tree.nodes[kids[0] as usize].name, "a");
        assert!(tree.nodes[0].size >= 450_000);
        let sum: u64 = kids.iter().map(|&k| tree.nodes[k as usize].size).sum();
        assert_eq!(sum, tree.nodes[0].size);
        let two = tree.nodes.iter().position(|n| &*n.name == "two.bin").unwrap() as u32;
        assert_eq!(tree.path(two), root.join("a/b/two.bin"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_folder_is_listed() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("chonk-test-locked-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("locked")).unwrap();
        fs::set_permissions(root.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();

        let h = scan::start(root.clone());
        let mut tree = Tree::new(root.clone());
        loop {
            match h.rx.recv().unwrap() {
                Msg::Done => break,
                m => tree.apply(m),
            }
        }
        fs::set_permissions(root.join("locked"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(tree.unreadable, vec![root.join("locked")]);
    }
}
