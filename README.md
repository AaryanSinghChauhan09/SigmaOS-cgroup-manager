# SigmaOS-cgroup-manager

cgroup v2 resource control management for SigmaOS.

## Features

- **Hierarchy**: Create/remove nested cgroups with parent tracking
- **Controllers**: cpu, cpu.weight, memory, pids, io, devices, hugetlb, rdma
- **Resource Limits**: CPU quota/weight, memory max/high, PIDs, IO bandwidth
- **PID Management**: Add/remove processes to cgroups
- **Effective Limits**: Inherited limit resolution root→leaf
- **Safety**: Cannot remove non-empty cgroups or those with children
- **JSON Persistence**: `$XDG_STATE_HOME/sigmaos/cgroup-manager.json`

## CLI

```
sigmaos-cgroup-manager list
sigmaos-cgroup-manager create <path>
sigmaos-cgroup-manager remove <path>
sigmaos-cgroup-manager get <path>
sigmaos-cgroup-manager set <path> <key> <val>
sigmaos-cgroup-manager add-pid <path> <pid>
sigmaos-cgroup-manager remove-pid <path> <pid>
sigmaos-cgroup-manager children <path>
sigmaos-cgroup-manager enable-controller <path> <controller>
sigmaos-cgroup-manager effective <path>
sigmaos-cgroup-manager path
```

## See Also

- [SigmaOS-process-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-process-manager)
- [SigmaOS-oom-guardian](https://github.com/AaryanSinghChauhan09/SigmaOS-oom-guardian)
- [SigmaOS-systemd](https://github.com/AaryanSinghChauhan09/SigmaOS-init-systemd)
