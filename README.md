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

## What's next

- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-process-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-process-manager) — Process lifecycle supervision with restart policies
- [SigmaOS-earlyoom](https://github.com/AaryanSinghChauhan09/SigmaOS-earlyoom) — earlyoom OOM-daemon wrapper — status/logs/config/service control.
- [SigmaOS-init-systemd](https://github.com/AaryanSinghChauhan09/SigmaOS-init-systemd) — Systemd init system component for SigmaOS. Provides systemd unit files for SigmaOS services and sets the default target to multi‑user. The installer can select this init system via the TUI.
