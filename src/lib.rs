//! SigmaOS cgroup-manager — cgroup v2 resource control management.

#![forbid(unsafe_code)]

pub mod cgroupfs;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

/// Errors that can occur in cgroup operations.
#[derive(Debug, Error)]
pub enum CgroupError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    #[error("Cgroup not found: {0}")]
    CgroupNotFound(String),
    #[error("Invalid cgroup path: {0}")]
    InvalidPath(String),
    #[error("Controller not available: {0}")]
    ControllerUnavailable(String),
}

/// cgroup v2 controllers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Controller {
    /// CPU bandwidth control.
    Cpu,
    /// CPU weight (relative share).
    CpuWeight,
    /// Memory limit and accounting.
    Memory,
    /// PIDs limit.
    Pids,
    /// IO bandwidth control.
    Io,
    /// Device access control (eBPF).
    Devices,
    /// HugeTLB accounting.
    Hugetlb,
    /// RDMA accounting.
    Rdma,
    /// Miscellaneous (custom controllers).
    Misc,
}

impl Controller {
    /// Returns the controller name as used in cgroupfs.
    pub fn as_str(&self) -> &str {
        match self {
            Controller::Cpu => "cpu",
            Controller::CpuWeight => "cpu.weight",
            Controller::Memory => "memory",
            Controller::Pids => "pids",
            Controller::Io => "io",
            Controller::Devices => "devices",
            Controller::Hugetlb => "hugetlb",
            Controller::Rdma => "rdma",
            Controller::Misc => "misc",
        }
    }
}

/// Resource limits applied to a cgroup.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ResourceLimits {
    /// CPU quota in microseconds per period (e.g. 100000 = 1 CPU).
    pub cpu_max: Option<u64>,
    /// CPU weight (1-10000, default 100).
    pub cpu_weight: Option<u32>,
    /// Memory limit in bytes.
    pub memory_max: Option<u64>,
    /// Memory high watermark in bytes.
    pub memory_high: Option<u64>,
    /// PIDs limit.
    pub pids_max: Option<u64>,
    /// IO weight (1-10000).
    pub io_weight: Option<u32>,
    /// IO read bandwidth max bytes per second.
    pub io_read_bps_max: Option<u64>,
    /// IO write bandwidth max bytes per second.
    pub io_write_bps_max: Option<u64>,
}

impl ResourceLimits {
    /// Returns true if any limit is set.
    pub fn is_empty(&self) -> bool {
        self.cpu_max.is_none()
            && self.cpu_weight.is_none()
            && self.memory_max.is_none()
            && self.memory_high.is_none()
            && self.pids_max.is_none()
            && self.io_weight.is_none()
            && self.io_read_bps_max.is_none()
            && self.io_write_bps_max.is_none()
    }

    /// Merges another limit set, preferring the other's Some values.
    pub fn merge(&mut self, other: &ResourceLimits) {
        if other.cpu_max.is_some() {
            self.cpu_max = other.cpu_max;
        }
        if other.cpu_weight.is_some() {
            self.cpu_weight = other.cpu_weight;
        }
        if other.memory_max.is_some() {
            self.memory_max = other.memory_max;
        }
        if other.memory_high.is_some() {
            self.memory_high = other.memory_high;
        }
        if other.pids_max.is_some() {
            self.pids_max = other.pids_max;
        }
        if other.io_weight.is_some() {
            self.io_weight = other.io_weight;
        }
        if other.io_read_bps_max.is_some() {
            self.io_read_bps_max = other.io_read_bps_max;
        }
        if other.io_write_bps_max.is_some() {
            self.io_write_bps_max = other.io_write_bps_max;
        }
    }
}

/// A cgroup in the hierarchy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cgroup {
    /// Path relative to the cgroup root, e.g. `/user.slice/app`.
    pub path: String,
    /// Parent cgroup path.
    pub parent: String,
    /// Resource limits.
    pub limits: ResourceLimits,
    /// PIDs of processes in this cgroup.
    pub pids: Vec<u32>,
    /// Controllers enabled for this cgroup (domain threaded etc).
    pub controllers: Vec<Controller>,
    /// When the cgroup was created.
    pub created_at: String,
}

/// cgroup manager state.
pub struct CgroupManager {
    /// Root of the managed hierarchy.
    pub root: String,
    /// Cgroups keyed by path.
    pub cgroups: HashMap<String, Cgroup>,
    /// Controllers available on this system.
    pub available_controllers: Vec<Controller>,
    /// State file path.
    pub state_path: PathBuf,
}

impl CgroupManager {
    /// Creates a new manager.
    pub fn new(root: String, state_path: PathBuf) -> Result<Self, CgroupError> {
        let mut cgroups = HashMap::new();
        let mut available_controllers = Vec::new();

        if state_path.exists() {
            #[derive(Deserialize)]
            struct Persist {
                cgroups: Vec<Cgroup>,
                available_controllers: Vec<String>,
            }
            let content = fs::read_to_string(&state_path)?;
            if let Ok(p) = serde_json::from_str::<Persist>(&content) {
                for c in p.cgroups {
                    cgroups.insert(c.path.clone(), c);
                }
                for name in p.available_controllers {
                    if let Some(ctrl) = parse_controller(&name) {
                        available_controllers.push(ctrl);
                    }
                }
            }
        }

        // Ensure root cgroup exists
        cgroups.entry(root.clone()).or_insert_with(|| Cgroup {
            path: root.clone(),
            parent: String::new(),
            limits: ResourceLimits::default(),
            pids: Vec::new(),
            controllers: Vec::new(),
            created_at: chrono::Utc::now().to_rfc3339(),
        });

        Ok(Self {
            root,
            cgroups,
            available_controllers,
            state_path,
        })
    }

    /// Persists state to disk.
    pub fn save(&self) -> Result<(), CgroupError> {
        #[derive(Serialize)]
        struct Persist<'a> {
            cgroups: Vec<&'a Cgroup>,
            available_controllers: Vec<String>,
        }
        if let Some(parent) = self.state_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let p = Persist {
            cgroups: self.cgroups.values().collect(),
            available_controllers: self
                .available_controllers
                .iter()
                .map(|c| c.as_str().to_string())
                .collect(),
        };
        fs::write(&self.state_path, serde_json::to_string_pretty(&p)?)?;
        Ok(())
    }

    /// Creates a cgroup at the given path.
    pub fn create(&mut self, path: &str) -> Result<(), CgroupError> {
        Self::validate_path(path)?;
        if self.cgroups.contains_key(path) {
            return Ok(());
        }
        let parent = path
            .rsplit_once('/')
            .map(|(p, _)| p.to_string())
            .unwrap_or_default();
        // Ensure parent exists (create recursively)
        if !parent.is_empty() && !self.cgroups.contains_key(&parent) {
            self.create(&parent)?;
        }
        self.cgroups.insert(
            path.to_string(),
            Cgroup {
                path: path.to_string(),
                parent,
                limits: ResourceLimits::default(),
                pids: Vec::new(),
                controllers: Vec::new(),
                created_at: chrono::Utc::now().to_rfc3339(),
            },
        );
        Ok(())
    }

    /// Removes an empty cgroup.
    pub fn remove(&mut self, path: &str) -> Result<(), CgroupError> {
        let cg = self
            .cgroups
            .get(path)
            .ok_or_else(|| CgroupError::CgroupNotFound(path.to_string()))?;
        if !cg.pids.is_empty() {
            return Err(CgroupError::InvalidPath(format!(
                "cgroup {} has processes",
                path
            )));
        }
        // Ensure no children
        let has_children = self.cgroups.values().any(|c| c.parent == path);
        if has_children {
            return Err(CgroupError::InvalidPath(format!(
                "cgroup {} has children",
                path
            )));
        }
        self.cgroups.remove(path);
        Ok(())
    }

    /// Gets a cgroup by path.
    pub fn get(&self, path: &str) -> Option<&Cgroup> {
        self.cgroups.get(path)
    }

    /// Gets a mutable cgroup.
    pub fn get_mut(&mut self, path: &str) -> Option<&mut Cgroup> {
        self.cgroups.get_mut(path)
    }

    /// Lists all cgroups, sorted by path.
    pub fn list(&self) -> Vec<&Cgroup> {
        let mut v: Vec<&Cgroup> = self.cgroups.values().collect();
        v.sort_by(|a, b| a.path.cmp(&b.path));
        v
    }

    /// Lists direct children of a cgroup.
    pub fn children(&self, path: &str) -> Vec<&Cgroup> {
        self.cgroups.values().filter(|c| c.parent == path).collect()
    }

    /// Sets resource limits on a cgroup.
    pub fn set_limits(&mut self, path: &str, limits: ResourceLimits) -> Result<(), CgroupError> {
        let cg = self
            .cgroups
            .get_mut(path)
            .ok_or_else(|| CgroupError::CgroupNotFound(path.to_string()))?;
        cg.limits.merge(&limits);
        Ok(())
    }

    /// Adds a PID to a cgroup.
    pub fn add_pid(&mut self, path: &str, pid: u32) -> Result<(), CgroupError> {
        let cg = self
            .cgroups
            .get_mut(path)
            .ok_or_else(|| CgroupError::CgroupNotFound(path.to_string()))?;
        if !cg.pids.contains(&pid) {
            cg.pids.push(pid);
        }
        Ok(())
    }

    /// Removes a PID from a cgroup.
    pub fn remove_pid(&mut self, path: &str, pid: u32) -> Result<bool, CgroupError> {
        let cg = self
            .cgroups
            .get_mut(path)
            .ok_or_else(|| CgroupError::CgroupNotFound(path.to_string()))?;
        let before = cg.pids.len();
        cg.pids.retain(|p| *p != pid);
        Ok(cg.pids.len() != before)
    }

    /// Enables a controller for a cgroup.
    pub fn enable_controller(
        &mut self,
        path: &str,
        controller: Controller,
    ) -> Result<(), CgroupError> {
        let cg = self
            .cgroups
            .get_mut(path)
            .ok_or_else(|| CgroupError::CgroupNotFound(path.to_string()))?;
        if !cg.controllers.contains(&controller) {
            cg.controllers.push(controller);
        }
        Ok(())
    }

    /// Computes the effective limits for a cgroup (own + inherited closest).
    pub fn effective_limits(&self, path: &str) -> ResourceLimits {
        let mut result = ResourceLimits::default();
        // Walk from root to target, applying limits in order (closer wins)
        let mut chain = Vec::new();
        let mut current = Some(path.to_string());
        while let Some(p) = current {
            if let Some(cg) = self.cgroups.get(&p) {
                chain.push(cg.clone());
                current = if cg.parent.is_empty() {
                    None
                } else {
                    Some(cg.parent.clone())
                };
            } else {
                break;
            }
        }
        chain.reverse(); // root first
        for cg in chain {
            result.merge(&cg.limits);
        }
        result
    }

    /// Validates a cgroup path.
    fn validate_path(path: &str) -> Result<(), CgroupError> {
        if path.is_empty() || !path.starts_with('/') {
            return Err(CgroupError::InvalidPath(path.to_string()));
        }
        if path.contains("..") {
            return Err(CgroupError::InvalidPath(path.to_string()));
        }
        Ok(())
    }
}

fn parse_controller(name: &str) -> Option<Controller> {
    match name {
        "cpu" => Some(Controller::Cpu),
        "cpu.weight" => Some(Controller::CpuWeight),
        "memory" => Some(Controller::Memory),
        "pids" => Some(Controller::Pids),
        "io" => Some(Controller::Io),
        "devices" => Some(Controller::Devices),
        "hugetlb" => Some(Controller::Hugetlb),
        "rdma" => Some(Controller::Rdma),
        "misc" => Some(Controller::Misc),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn mgr() -> (tempfile::TempDir, CgroupManager) {
        let dir = tempdir().unwrap();
        let path = dir.path().join("cgroups.json");
        let m = CgroupManager::new("/".to_string(), path).unwrap();
        (dir, m)
    }

    #[test]
    fn test_create_cgroup() {
        let (_d, mut m) = mgr();
        m.create("/user.slice").unwrap();
        assert!(m.get("/user.slice").is_some());
        assert_eq!(m.get("/user.slice").unwrap().parent, "");
    }

    #[test]
    fn test_create_nested() {
        let (_d, mut m) = mgr();
        m.create("/a/b/c").unwrap();
        assert!(m.get("/a").is_some());
        assert!(m.get("/a/b").is_some());
        assert!(m.get("/a/b/c").is_some());
        assert_eq!(m.get("/a/b/c").unwrap().parent, "/a/b");
    }

    #[test]
    fn test_invalid_path() {
        let (_d, mut m) = mgr();
        assert!(m.create("relative").is_err());
        assert!(m.create("/a/../b").is_err());
    }

    #[test]
    fn test_remove_empty() {
        let (_d, mut m) = mgr();
        m.create("/test").unwrap();
        m.remove("/test").unwrap();
        assert!(m.get("/test").is_none());
    }

    #[test]
    fn test_remove_with_processes() {
        let (_d, mut m) = mgr();
        m.create("/test").unwrap();
        m.add_pid("/test", 1234).unwrap();
        assert!(m.remove("/test").is_err());
    }

    #[test]
    fn test_remove_with_children() {
        let (_d, mut m) = mgr();
        m.create("/parent/child").unwrap();
        assert!(m.remove("/parent").is_err());
    }

    #[test]
    fn test_set_limits() {
        let (_d, mut m) = mgr();
        m.create("/limited").unwrap();
        m.set_limits(
            "/limited",
            ResourceLimits {
                cpu_max: Some(100000),
                memory_max: Some(1_000_000_000),
                pids_max: Some(100),
                ..Default::default()
            },
        )
        .unwrap();
        let cg = m.get("/limited").unwrap();
        assert_eq!(cg.limits.cpu_max, Some(100000));
        assert_eq!(cg.limits.memory_max, Some(1_000_000_000));
    }

    #[test]
    fn test_pid_management() {
        let (_d, mut m) = mgr();
        m.create("/procs").unwrap();
        m.add_pid("/procs", 100).unwrap();
        m.add_pid("/procs", 200).unwrap();
        assert_eq!(m.get("/procs").unwrap().pids.len(), 2);
        assert!(m.remove_pid("/procs", 100).unwrap());
        assert_eq!(m.get("/procs").unwrap().pids.len(), 1);
    }

    #[test]
    fn test_effective_limits_inheritance() {
        let (_d, mut m) = mgr();
        m.create("/parent").unwrap();
        m.create("/parent/child").unwrap();
        m.set_limits(
            "/parent",
            ResourceLimits {
                memory_max: Some(500),
                ..Default::default()
            },
        )
        .unwrap();
        m.set_limits(
            "/parent/child",
            ResourceLimits {
                pids_max: Some(50),
                ..Default::default()
            },
        )
        .unwrap();

        let eff = m.effective_limits("/parent/child");
        assert_eq!(eff.memory_max, Some(500)); // inherited
        assert_eq!(eff.pids_max, Some(50)); // own
    }

    #[test]
    fn test_children_listing() {
        let (_d, mut m) = mgr();
        m.create("/a/b").unwrap();
        m.create("/a/c").unwrap();
        m.create("/a/b/d").unwrap();

        let children = m.children("/a");
        assert_eq!(children.len(), 2); // b and c
        let grandchildren = m.children("/a/b");
        assert_eq!(grandchildren.len(), 1); // d
    }

    #[test]
    fn test_controller_enable() {
        let (_d, mut m) = mgr();
        m.create("/ctrl").unwrap();
        m.enable_controller("/ctrl", Controller::Memory).unwrap();
        assert!(m
            .get("/ctrl")
            .unwrap()
            .controllers
            .contains(&Controller::Memory));
    }

    #[test]
    fn test_persistence() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("cgroups.json");
        let mut m = CgroupManager::new("/".to_string(), path.clone()).unwrap();
        m.create("/persistent").unwrap();
        m.save().unwrap();

        let loaded = CgroupManager::new("/".to_string(), path).unwrap();
        assert!(loaded.get("/persistent").is_some());
    }
}
