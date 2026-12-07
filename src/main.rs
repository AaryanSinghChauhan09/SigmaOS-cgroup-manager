use sigmaos_cgroup_manager::cgroupfs;
use sigmaos_cgroup_manager::{CgroupManager, Controller, ResourceLimits};
use std::path::PathBuf;
use std::process;

fn state_path() -> PathBuf {
    dirs::state_dir()
        .map(|p| p.join("sigmaos/cgroup-manager.json"))
        .unwrap_or_else(|| PathBuf::from("/var/lib/sigmaos/cgroup-manager.json"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: {} <command> [args]", args[0]);
        eprintln!("Commands:");
        eprintln!("  list                    List cgroups");
        eprintln!("  create <path>           Create cgroup");
        eprintln!("  remove <path>           Remove empty cgroup");
        eprintln!("  get <path>              Show cgroup details");
        eprintln!("  set <path> <key> <val>  Set limit (cpu-max, mem-max, pids-max, cpu-weight)");
        eprintln!("  add-pid <path> <pid>    Add process");
        eprintln!("  remove-pid <path> <pid> Remove process");
        eprintln!("  children <path>         List children");
        eprintln!("  enable-controller <path> <controller>");
        eprintln!("  effective <path>        Show effective limits");
        eprintln!("  path                    Show state path");
        eprintln!("  fs-controllers          List available cgroup v2 controllers");
        eprintln!("  fs-children <path>      List sub-cgroups in cgroupfs");
        eprintln!("  fs-mkdir <path>         Create real cgroup directory");
        eprintln!("  fs-rmdir <path>         Remove empty real cgroup");
        eprintln!("  fs-procs <path>         List PIDs in real cgroup");
        eprintln!("  fs-addpid <path> <pid>  Move PID into real cgroup");
        eprintln!("  fs-get <path> <file>    Read interface file (cpu.max, memory.max...)");
        eprintln!("  fs-set <path> <file> <value>  Write interface file");
        eprintln!("  fs-enable <path> <ctrl> Enable controller for children (repeatable via +)");
        process::exit(1);
    }

    let mut mgr = CgroupManager::new("/".to_string(), state_path())?;

    match args[1].as_str() {
        "list" => {
            for cg in mgr.list() {
                println!(
                    "{} parent={} pids={} limits_set={}",
                    cg.path,
                    cg.parent,
                    cg.pids.len(),
                    !cg.limits.is_empty()
                );
            }
        }
        "create" => {
            if args.len() < 3 {
                eprintln!("Usage: {} create <path>", args[0]);
                process::exit(1);
            }
            mgr.create(&args[2])?;
            mgr.save()?;
            println!("Created {}", args[2]);
        }
        "remove" => {
            if args.len() < 3 {
                eprintln!("Usage: {} remove <path>", args[0]);
                process::exit(1);
            }
            mgr.remove(&args[2])?;
            mgr.save()?;
            println!("Removed {}", args[2]);
        }
        "get" => {
            if args.len() < 3 {
                eprintln!("Usage: {} get <path>", args[0]);
                process::exit(1);
            }
            match mgr.get(&args[2]) {
                Some(cg) => println!("{}", serde_json::to_string_pretty(cg)?),
                None => {
                    eprintln!("Cgroup not found");
                    process::exit(1);
                }
            }
        }
        "set" => {
            if args.len() < 5 {
                eprintln!("Usage: {} set <path> <key> <val>", args[0]);
                process::exit(1);
            }
            let val: u64 = args[4].parse()?;
            let limits = match args[3].as_str() {
                "cpu-max" => ResourceLimits {
                    cpu_max: Some(val),
                    ..Default::default()
                },
                "mem-max" => ResourceLimits {
                    memory_max: Some(val),
                    ..Default::default()
                },
                "mem-high" => ResourceLimits {
                    memory_high: Some(val),
                    ..Default::default()
                },
                "pids-max" => ResourceLimits {
                    pids_max: Some(val),
                    ..Default::default()
                },
                "cpu-weight" => ResourceLimits {
                    cpu_weight: Some(val as u32),
                    ..Default::default()
                },
                "io-weight" => ResourceLimits {
                    io_weight: Some(val as u32),
                    ..Default::default()
                },
                "io-read-bps" => ResourceLimits {
                    io_read_bps_max: Some(val),
                    ..Default::default()
                },
                "io-write-bps" => ResourceLimits {
                    io_write_bps_max: Some(val),
                    ..Default::default()
                },
                _ => {
                    eprintln!("Unknown limit key");
                    process::exit(1);
                }
            };
            mgr.set_limits(&args[2], limits)?;
            mgr.save()?;
            println!("Limit set");
        }
        "add-pid" => {
            if args.len() < 4 {
                eprintln!("Usage: {} add-pid <path> <pid>", args[0]);
                process::exit(1);
            }
            let pid: u32 = args[3].parse()?;
            mgr.add_pid(&args[2], pid)?;
            mgr.save()?;
            println!("PID added");
        }
        "remove-pid" => {
            if args.len() < 4 {
                eprintln!("Usage: {} remove-pid <path> <pid>", args[0]);
                process::exit(1);
            }
            let pid: u32 = args[3].parse()?;
            mgr.remove_pid(&args[2], pid)?;
            mgr.save()?;
            println!("PID removed");
        }
        "children" => {
            if args.len() < 3 {
                eprintln!("Usage: {} children <path>", args[0]);
                process::exit(1);
            }
            for c in mgr.children(&args[2]) {
                println!("{}", c.path);
            }
        }
        "enable-controller" => {
            if args.len() < 4 {
                eprintln!("Usage: {} enable-controller <path> <controller>", args[0]);
                process::exit(1);
            }
            let ctrl = match args[3].as_str() {
                "cpu" => Controller::Cpu,
                "cpu.weight" => Controller::CpuWeight,
                "memory" => Controller::Memory,
                "pids" => Controller::Pids,
                "io" => Controller::Io,
                "devices" => Controller::Devices,
                "hugetlb" => Controller::Hugetlb,
                "rdma" => Controller::Rdma,
                _ => {
                    eprintln!("Unknown controller");
                    process::exit(1);
                }
            };
            mgr.enable_controller(&args[2], ctrl)?;
            mgr.save()?;
            println!("Controller enabled");
        }
        "effective" => {
            if args.len() < 3 {
                eprintln!("Usage: {} effective <path>", args[0]);
                process::exit(1);
            }
            let lim = mgr.effective_limits(&args[2]);
            println!("{}", serde_json::to_string_pretty(&lim)?);
        }
        "path" => println!("{}", state_path().display()),
        "fs-controllers" => {
            for c in cgroupfs::controllers(std::path::Path::new("/sys/fs/cgroup"))? {
                println!("{c}");
            }
        }
        "fs-children" => {
            let path = args.get(2).map(String::as_str).unwrap_or("/");
            for c in cgroupfs::children(std::path::Path::new("/sys/fs/cgroup"), path)
                .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?
            {
                println!("{c}");
            }
        }
        "fs-mkdir" => {
            let path = args.get(2).map(String::as_str).unwrap_or("");
            let dir = cgroupfs::mkdir(std::path::Path::new("/sys/fs/cgroup"), path)
                .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?;
            println!("created {}", dir.display());
        }
        "fs-rmdir" => {
            let path = args.get(2).map(String::as_str).unwrap_or("");
            cgroupfs::rmdir(std::path::Path::new("/sys/fs/cgroup"), path)
                .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?;
            println!("removed {path}");
        }
        "fs-procs" => {
            let path = args.get(2).map(String::as_str).unwrap_or("/");
            for pid in cgroupfs::procs(std::path::Path::new("/sys/fs/cgroup"), path)
                .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?
            {
                println!("{pid}");
            }
        }
        "fs-addpid" => {
            let (path, pid) = match (args.get(2), args.get(3)) {
                (Some(p), Some(pid)) => (p.as_str(), pid.parse::<u32>()?),
                _ => {
                    eprintln!("Usage: {} fs-addpid <path> <pid>", args[0]);
                    process::exit(1);
                }
            };
            cgroupfs::add_pid(std::path::Path::new("/sys/fs/cgroup"), path, pid)
                .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?;
            println!("moved {pid} -> {path}");
        }
        "fs-get" => {
            let (path, file) = match (args.get(2), args.get(3)) {
                (Some(p), Some(f)) => (p.as_str(), f.as_str()),
                _ => {
                    eprintln!("Usage: {} fs-get <path> <file>", args[0]);
                    process::exit(1);
                }
            };
            let v = cgroupfs::get_file(std::path::Path::new("/sys/fs/cgroup"), path, file)
                .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?;
            println!("{v}");
        }
        "fs-set" => {
            let (path, file, value) = match (args.get(2), args.get(3), args.get(4)) {
                (Some(p), Some(f), Some(v)) => (p.as_str(), f.as_str(), v.as_str()),
                _ => {
                    eprintln!("Usage: {} fs-set <path> <file> <value>", args[0]);
                    process::exit(1);
                }
            };
            cgroupfs::set_file(std::path::Path::new("/sys/fs/cgroup"), path, file, value)
                .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?;
            println!("{path}/{file} = {value}");
        }
        "fs-enable" => {
            let (path, ctrl) = match (args.get(2), args.get(3)) {
                (Some(p), Some(c)) => (p.as_str(), c.as_str()),
                _ => {
                    eprintln!("Usage: {} fs-enable <path> <controller>", args[0]);
                    process::exit(1);
                }
            };
            let dir = cgroupfs::resolve(std::path::Path::new("/sys/fs/cgroup"), path)
                .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?;
            cgroupfs::set_subtree_control(&dir, &[ctrl], &[])
                .map_err(|e| -> Box<dyn std::error::Error> { Box::new(e) })?;
            println!("enabled {ctrl} under {path}");
        }
        _ => {
            eprintln!("Unknown command: {}", args[1]);
            process::exit(1);
        }
    }
    Ok(())
}
