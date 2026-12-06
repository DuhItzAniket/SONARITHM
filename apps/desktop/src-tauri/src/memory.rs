// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Resident memory of the app and its web view (PB-10, B05-T07): the host process alone, and
//! the host with every process it started, directly or not (WebView2's browser and renderer
//! processes on Windows, the web and network processes of `WebKitGTK` on Linux, and of
//! `WebKit` on macOS).
//!
//! Read with the operating system's own tools, as the stream soak does, so no unsafe code or
//! new dependency is needed: `/proc` on Linux, CIM through PowerShell on Windows (the working
//! set), `ps` on macOS. Sampling is slow (a process listing each time), which is fine at a
//! few seconds apart.

use std::collections::BTreeMap;
use std::process::Command;
use std::sync::{Mutex, PoisonError};

/// One process: its parent and its resident bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ProcessMemory {
    pub(crate) pid: u32,
    pub(crate) parent: u32,
    pub(crate) resident: u64,
}

/// The resident bytes of `root` alone, and of `root` with all its descendants.
pub(crate) fn tree_resident(processes: &[ProcessMemory], root: u32) -> Option<(u64, u64)> {
    let own = processes.iter().find(|p| p.pid == root)?.resident;
    let mut children: BTreeMap<u32, Vec<&ProcessMemory>> = BTreeMap::new();
    for process in processes {
        if process.pid != process.parent {
            children.entry(process.parent).or_default().push(process);
        }
    }
    let mut total = own;
    let mut stack = vec![root];
    // A process listing taken at one moment has no cycles; the visit count bounds it anyway.
    let mut visited = 0_usize;
    while let Some(pid) = stack.pop() {
        visited += 1;
        if visited > processes.len() {
            break;
        }
        for child in children.get(&pid).into_iter().flatten() {
            total += child.resident;
            stack.push(child.pid);
        }
    }
    Some((own, total))
}

/// Every process with its parent and resident bytes, or `None` if the listing failed.
pub(crate) fn processes() -> Option<Vec<ProcessMemory>> {
    if cfg!(target_os = "linux") {
        linux_processes()
    } else if cfg!(windows) {
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Get-CimInstance Win32_Process | ForEach-Object { \"$($_.ProcessId),$($_.ParentProcessId),$($_.WorkingSetSize)\" }",
            ])
            .output()
            .ok()?;
        Some(parse_rows(&String::from_utf8_lossy(&out.stdout), ',', 1))
    } else {
        let out = Command::new("ps")
            .args(["-A", "-o", "pid=,ppid=,rss="])
            .output()
            .ok()?;
        // `ps` reports kibibytes.
        Some(parse_rows(&String::from_utf8_lossy(&out.stdout), ' ', 1024))
    }
}

/// Rows of "pid, parent, resident" separated by `separator`, the resident value times `unit`.
pub(crate) fn parse_rows(text: &str, separator: char, unit: u64) -> Vec<ProcessMemory> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split(separator).filter(|f| !f.trim().is_empty());
            let pid = fields.next()?.trim().parse().ok()?;
            let parent = fields.next()?.trim().parse().ok()?;
            let resident: u64 = fields.next()?.trim().parse().ok()?;
            Some(ProcessMemory {
                pid,
                parent,
                resident: resident.saturating_mul(unit),
            })
        })
        .collect()
}

fn linux_processes() -> Option<Vec<ProcessMemory>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir("/proc").ok()?.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|n| n.parse().ok()) else {
            continue;
        };
        let Ok(status) = std::fs::read_to_string(entry.path().join("status")) else {
            continue;
        };
        let field = |name: &str| {
            status
                .lines()
                .find(|l| l.starts_with(name))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse::<u64>().ok())
        };
        // Kernel threads have no VmRSS line: they hold no user memory.
        let (Some(parent), Some(kib)) = (field("PPid:"), field("VmRSS:")) else {
            continue;
        };
        found.push(ProcessMemory {
            pid,
            parent: u32::try_from(parent).unwrap_or(0),
            resident: kib * 1024,
        });
    }
    Some(found)
}

/// The peaks seen so far, shared between the sampling thread and the report.
#[derive(Default)]
pub(crate) struct MemoryPeaks(Mutex<Peaks>);

/// Peak resident bytes, and how many samples succeeded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Peaks {
    pub(crate) host: u64,
    pub(crate) total: u64,
    pub(crate) samples: u32,
}

impl MemoryPeaks {
    /// Takes one sample of this process and its descendants.
    pub(crate) fn sample(&self) {
        let Some((host, total)) =
            processes().and_then(|all| tree_resident(&all, std::process::id()))
        else {
            return;
        };
        let mut peaks = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        peaks.host = peaks.host.max(host);
        peaks.total = peaks.total.max(total);
        peaks.samples += 1;
    }

    /// The peaks so far.
    pub(crate) fn get(&self) -> Peaks {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, parent: u32, resident: u64) -> ProcessMemory {
        ProcessMemory {
            pid,
            parent,
            resident,
        }
    }

    #[test]
    fn pb_10_the_tree_counts_the_host_and_every_descendant() {
        let all = [
            p(1, 0, 1000),
            p(10, 1, 100), // the host
            p(11, 10, 50), // its web view's browser process
            p(12, 11, 25), // a renderer under that
            p(13, 1, 7),   // unrelated
            p(14, 13, 3),  // unrelated
        ];
        assert_eq!(tree_resident(&all, 10), Some((100, 175)));
        assert_eq!(tree_resident(&all, 99), None);
    }

    #[test]
    fn pb_10_listings_parse_in_each_format() {
        let windows = "4,0,8192\r\n10,4,104857600\r\nnot,a,row\r\n";
        assert_eq!(
            parse_rows(windows, ',', 1),
            vec![p(4, 0, 8192), p(10, 4, 104_857_600)]
        );
        let ps = "    1     0  1024\n   10     1 20480\n";
        assert_eq!(
            parse_rows(ps, ' ', 1024),
            vec![p(1, 0, 1024 * 1024), p(10, 1, 20480 * 1024)]
        );
    }

    #[test]
    fn pb_10_this_process_is_listed() {
        // The OS listing works where the tests run, and finds this process.
        let all = processes().unwrap_or_default();
        let found = tree_resident(&all, std::process::id());
        assert!(matches!(found, Some((host, _)) if host > 0), "{found:?}");
    }
}
