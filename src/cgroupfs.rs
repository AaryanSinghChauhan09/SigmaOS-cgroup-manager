// SPDX-License-Identifier: GPL-3.0-or-later
//! cgroup v2 filesystem operations against a cgroup2 mount (default
//! `/sys/fs/cgroup`). Read ops are unprivileged; mkdir/rmdir/procs/set
//! require write access (typically root or delegated subtree).

use std::fs;
use std::path::{Path, PathBuf};

/// Errors from cgroupfs operations.
#[derive(Debug)]
pub enum CgroupFsError {
    /// Underlying I/O error.
    Io(std::io::Error),
    /// The requested cgroup directory doesn't exist.
    NotFound(String),
    /// Path escapes the cgroup root or is otherwise invalid.
    InvalidPath(String),
}

impl std::fmt::Display for CgroupFsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "cgroupfs: {e}"),
            Self::NotFound(p) => write!(f, "cgroup not found: {p}"),
            Self::InvalidPath(p) => write!(f, "invalid cgroup path: {p}"),
        }
    }
}

impl std::error::Error for CgroupFsError {}

impl From<std::io::Error> for CgroupFsError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// Resolve a relative cgroup path ("/" or "/a/b") under `root`, rejecting
/// traversal outside the root.
pub fn resolve(root: &Path, rel: &str) -> Result<PathBuf, CgroupFsError> {
    let rel = rel.trim();
    if rel.is_empty() {
        return Ok(root.to_path_buf());
    }
    let rel = rel.trim_start_matches('/');
    if rel.split('/').any(|c| c == "..") {
        return Err(CgroupFsError::InvalidPath(rel.to_string()));
    }
    Ok(root.join(rel))
}

/// Controllers available at `root` (from `cgroup.controllers`).
pub fn controllers(root: &Path) -> std::io::Result<Vec<String>> {
    let text = fs::read_to_string(root.join("cgroup.controllers"))?;
    Ok(text.split_whitespace().map(String::from).collect())
}

/// Controllers delegated to children of `dir` (`cgroup.subtree_control`).
pub fn subtree_control(dir: &Path) -> std::io::Result<Vec<String>> {
    let text = fs::read_to_string(dir.join("cgroup.subtree_control"))?;
    Ok(text.split_whitespace().map(String::from).collect())
}

/// Enable/disable controllers for children of `dir`.
/// `add`/`remove` are space-separated controller names.
pub fn set_subtree_control(dir: &Path, add: &[&str], remove: &[&str]) -> Result<(), CgroupFsError> {
    let cur = subtree_control(dir).unwrap_or_default();
    let mut next: Vec<String> = cur
        .iter()
        .filter(|c| !remove.contains(&c.as_str()))
        .cloned()
        .collect();
    for c in add {
        if !next.iter().any(|x| x == c) {
            next.push((*c).to_string());
        }
    }
    fs::write(
        dir.join("cgroup.subtree_control"),
        format!("{}\n", next.join(" ")),
    )?;
    Ok(())
}

/// Create a cgroup directory.
pub fn mkdir(root: &Path, rel: &str) -> Result<PathBuf, CgroupFsError> {
    let dir = resolve(root, rel)?;
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Remove an empty cgroup directory.
pub fn rmdir(root: &Path, rel: &str) -> Result<(), CgroupFsError> {
    let dir = resolve(root, rel)?;
    if !dir.is_dir() {
        return Err(CgroupFsError::NotFound(dir.display().to_string()));
    }
    fs::remove_dir(&dir)?;
    Ok(())
}

/// Write a PID into `cgroup.procs`.
pub fn add_pid(root: &Path, rel: &str, pid: u32) -> Result<(), CgroupFsError> {
    let dir = resolve(root, rel)?;
    if !dir.is_dir() {
        return Err(CgroupFsError::NotFound(dir.display().to_string()));
    }
    fs::write(dir.join("cgroup.procs"), format!("{pid}\n"))?;
    Ok(())
}

/// List PIDs in `cgroup.procs`.
pub fn procs(root: &Path, rel: &str) -> Result<Vec<u32>, CgroupFsError> {
    let dir = resolve(root, rel)?;
    let text = fs::read_to_string(dir.join("cgroup.procs"))?;
    Ok(text
        .split_whitespace()
        .filter_map(|s| s.parse().ok())
        .collect())
}

/// Write an interface file (e.g. `cpu.max`, `memory.max`, `pids.max`).
pub fn set_file(root: &Path, rel: &str, file: &str, value: &str) -> Result<(), CgroupFsError> {
    let dir = resolve(root, rel)?;
    if !dir.is_dir() {
        return Err(CgroupFsError::NotFound(dir.display().to_string()));
    }
    fs::write(dir.join(file), format!("{value}\n"))?;
    Ok(())
}

/// Read an interface file.
pub fn get_file(root: &Path, rel: &str, file: &str) -> Result<String, CgroupFsError> {
    let dir = resolve(root, rel)?;
    Ok(fs::read_to_string(dir.join(file))?.trim_end().to_string())
}

/// List immediate sub-cgroups of `rel`.
pub fn children(root: &Path, rel: &str) -> Result<Vec<String>, CgroupFsError> {
    let dir = resolve(root, rel)?;
    let mut out = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if entry.file_type()?.is_dir() && !name.starts_with('.') {
            out.push(name.to_string());
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_rejects_traversal() {
        let root = Path::new("/sys/fs/cgroup");
        assert!(resolve(root, "/../etc").is_err());
        assert!(resolve(root, "a/../../b").is_err());
        assert_eq!(resolve(root, "/a/b").unwrap(), root.join("a/b"));
        assert_eq!(resolve(root, "/").unwrap(), root);
    }

    #[test]
    fn live_controllers_readable() {
        // /sys/fs/cgroup may not be mounted in CI; skip silently if absent.
        let root = Path::new("/sys/fs/cgroup");
        if root.join("cgroup.controllers").exists() {
            let ctrls = controllers(root).unwrap();
            assert!(
                ctrls.contains(&"memory".to_string())
                    || ctrls.contains(&"cpu".to_string())
                    || !ctrls.is_empty()
            );
        }
    }
}
