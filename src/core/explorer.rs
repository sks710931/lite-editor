//! Lazy file tree for the explorer sidebar.
//!
//! Only expanded directories are read from disk and kept in memory. Collapsing a
//! directory drops its cached entries (and those of its descendants), so memory
//! stays proportional to what is visible, and re-expanding shows fresh contents.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Maximum directory entries cached per expanded folder to prevent OOM on multi-million-file folders (`R1.2.8`).
pub const MAX_ENTRIES_PER_DIR: usize = 50_000;
/// Maximum simultaneously expanded subdirectories retained in the tree cache (`R1.2.8`).
pub const MAX_EXPANDED_DIRS: usize = 512;

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
}

pub struct Explorer {
    pub root: PathBuf,
    children: HashMap<PathBuf, Vec<Entry>>,
    expanded: HashSet<PathBuf>,
}

/// One visible line of the tree.
pub struct Row<'a> {
    pub depth: usize,
    pub entry: &'a Entry,
    pub expanded: bool,
}

impl Explorer {
    pub fn open(root: PathBuf) -> std::io::Result<Self> {
        let entries = read_dir(&root)?;
        let mut children = HashMap::new();
        children.insert(root.clone(), entries);
        Ok(Self {
            root,
            children,
            expanded: HashSet::new(),
        })
    }

    pub fn root_name(&self) -> String {
        self.root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.root.display().to_string())
    }

    /// Expand or collapse a directory. Returns an error message if it can't be read.
    pub fn toggle(&mut self, dir: &Path) -> Result<(), String> {
        if self.expanded.remove(dir) {
            // Free memory for the collapsed subtree.
            self.children
                .retain(|p, _| p == &self.root || !p.starts_with(dir));
            self.expanded.retain(|p| !p.starts_with(dir));
            Ok(())
        } else {
            if self.expanded.len() >= MAX_EXPANDED_DIRS {
                return Err(format!(
                    "Too many folders expanded (limit {MAX_EXPANDED_DIRS}); collapse unused folders first"
                ));
            }
            let entries = read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            self.children.insert(dir.to_path_buf(), entries);
            self.expanded.insert(dir.to_path_buf());
            Ok(())
        }
    }

    /// Flattened list of visible rows, in display order.
    pub fn rows(&self) -> Vec<Row<'_>> {
        let mut out = Vec::new();
        self.push_rows(&self.root, 0, &mut out);
        out
    }

    /// Number of directories whose entries are currently cached in memory.
    pub fn cached_dir_count(&self) -> usize {
        self.children.len()
    }

    /// Number of currently expanded subdirectories.
    pub fn expanded_count(&self) -> usize {
        self.expanded.len()
    }

    fn push_rows<'a>(&'a self, dir: &Path, depth: usize, out: &mut Vec<Row<'a>>) {
        let Some(entries) = self.children.get(dir) else {
            return;
        };
        for entry in entries {
            let expanded = entry.is_dir && self.expanded.contains(&entry.path);
            out.push(Row {
                depth,
                entry,
                expanded,
            });
            if expanded {
                self.push_rows(&entry.path, depth + 1, out);
            }
        }
    }
}

/// Read one directory level: folders first, then files, each sorted case-insensitively.
fn read_dir(dir: &Path) -> std::io::Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .take(MAX_ENTRIES_PER_DIR)
        .map(|e| {
            let path = e.path();
            // file_type() doesn't follow symlinks; fall back to metadata for links.
            let is_dir = e
                .file_type()
                .map(|t| {
                    if t.is_symlink() {
                        path.is_dir()
                    } else {
                        t.is_dir()
                    }
                })
                .unwrap_or(false);
            Entry {
                name: e.file_name().to_string_lossy().into_owned(),
                path,
                is_dir,
            }
        })
        .collect();
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}
