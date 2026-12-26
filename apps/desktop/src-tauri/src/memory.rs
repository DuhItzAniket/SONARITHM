// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Memory of the app and its web view (PB-10, B05-T07): the host process alone, and the host
//! with every process it started, directly or not (WebView2's browser, GPU and renderer
//! processes on Windows, the web and network processes of `WebKitGTK` on Linux, and of
//! `WebKit` on macOS).
//!
//! Two kinds of figure, because working sets count pages shared between processes once per
//! process (F-231):
//!
//! - **Resident** (the working set, or RSS): what each process maps, shared pages included.
//!   Summed over the app it is an upper bound.
//! - **Private**: the memory that is the app's own. On Windows, private bytes (committed
//!   private memory, resident or not); on Linux, the proportional set size (PSS) from
//!   `smaps_rollup`, which shares each shared page among the processes that map it. PB-10 is
//!   judged on this sum (12 §8, decided 2026-12-06). macOS's `ps` gives no private figure, so
//!   there the resident sum stands in. Windows also gives the private working set (the
//!   resident part of the private memory), reported beside it.
//!
//! Read with the operating system's own tools, as the stream soak does, so no unsafe code or
//! new dependency is needed: CIM through PowerShell on Windows, `/proc` on Linux, `ps` on
//! macOS. Sampling is slow (a process listing each time), which is fine at a few seconds
//! apart. The tool that lists the processes is itself a child of the app (PowerShell takes
//! about 70 MB of private memory), so it is left out of the sum, by its process ID.

use std::collections::BTreeMap;
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError};

/// One process and its memory, in bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ProcessMemory {
    pub(crate) pid: u32,
    pub(crate) parent: u32,
    /// The executable's name, for the breakdown.
    pub(crate) name: String,
    /// Working set (Windows) or resident set (Linux, macOS), shared pages included.
    pub(crate) resident: u64,
    /// Private bytes (Windows) or PSS (Linux); `None` where the system gives none.
    pub(crate) private: Option<u64>,
    /// The private working set (Windows only).
    pub(crate) private_resident: Option<u64>,
}

/// Memory summed over some processes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Usage {
    pub(crate) resident: u64,
    /// `None` when any process lacked the figure.
    pub(crate) private: Option<u64>,
    pub(crate) private_resident: Option<u64>,
}

impl Usage {
    fn of(process: &ProcessMemory) -> Self {
        Self {
            resident: process.resident,
            private: process.private,
            private_resident: process.private_resident,
        }
    }

    fn add(self, other: Self) -> Self {
        Self {
            resident: self.resident + other.resident,
            private: self.private.zip(other.private).map(|(a, b)| a + b),
            private_resident: self
                .private_resident
                .zip(other.private_resident)
                .map(|(a, b)| a + b),
        }
    }
}

/// `root` alone, `root` with all its descendants, and the processes counted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Tree {
    pub(crate) host: Usage,
    pub(crate) total: Usage,
    pub(crate) members: Vec<ProcessMemory>,
}

/// The memory of `root` and of every process under it, or `None` if `root` is not listed.
/// `probe`, the process started to take the listing, is not counted, nor is anything under
/// it.
pub(crate) fn tree(processes: &[ProcessMemory], root: u32, probe: Option<u32>) -> Option<Tree> {
    let host = processes.iter().find(|p| p.pid == root)?;
    let mut children: BTreeMap<u32, Vec<&ProcessMemory>> = BTreeMap::new();
    for process in processes {
        if process.pid != process.parent {
            children.entry(process.parent).or_default().push(process);
        }
    }
    let mut total = Usage::of(host);
    let mut members = vec![host.clone()];
    let mut stack = vec![root];
    // A process listing taken at one moment has no cycles; the visit count bounds it anyway.
    let mut visited = 0_usize;
    while let Some(pid) = stack.pop() {
        visited += 1;
        if visited > processes.len() {
            break;
        }
        for child in children.get(&pid).into_iter().flatten() {
            if probe == Some(child.pid) {
                continue;
            }
            total = total.add(Usage::of(child));
            members.push((*child).clone());
            stack.push(child.pid);
        }
    }
    Some(Tree {
        host: Usage::of(host),
        total,
        members,
    })
}

/// The processes running at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Listing {
    pub(crate) processes: Vec<ProcessMemory>,
    /// The process started to take this listing, where one was: it is listed too.
    pub(crate) probe: Option<u32>,
}

/// Runs `command` to its end: its process ID and what it wrote.
fn probe(command: &mut Command) -> Option<(u32, String)> {
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let pid = child.id();
    let out = child.wait_with_output().ok()?;
    Some((pid, String::from_utf8_lossy(&out.stdout).into_owned()))
}

/// Every process with its parent and memory, or `None` if the listing failed.
pub(crate) fn processes() -> Option<Listing> {
    if cfg!(target_os = "linux") {
        Some(Listing {
            processes: linux_processes()?,
            probe: None,
        })
    } else if cfg!(windows) {
        let (pid, text) = probe(Command::new("powershell").args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | ForEach-Object { \"$($_.IDProcess)|$($_.CreatingProcessID)|$($_.Name)|$($_.WorkingSet)|$($_.PrivateBytes)|$($_.WorkingSetPrivate)\" }",
        ]))?;
        Some(Listing {
            processes: parse_windows(&text),
            probe: Some(pid),
        })
    } else {
        let (pid, text) = probe(Command::new("ps").args(["-A", "-o", "pid=,ppid=,rss=,comm="]))?;
        Some(Listing {
            processes: parse_ps(&text),
            probe: Some(pid),
        })
    }
}

/// Rows of `pid|parent|name|working set|private bytes|private working set` (bytes), as the
/// Windows query writes them. The `_Total` and `Idle` rows have process ID 0 and are kept
/// out.
pub(crate) fn parse_windows(text: &str) -> Vec<ProcessMemory> {
    text.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.trim().split('|').collect();
            let [pid, parent, name, resident, private, private_resident] = fields.as_slice() else {
                return None;
            };
            let pid: u32 = pid.parse().ok()?;
            if pid == 0 {
                return None;
            }
            Some(ProcessMemory {
                pid,
                parent: parent.parse().ok()?,
                name: (*name).to_owned(),
                resident: resident.parse().ok()?,
                private: private.parse().ok(),
                private_resident: private_resident.parse().ok(),
            })
        })
        .collect()
}

/// Rows of `pid ppid rss command` from `ps`, the resident size in kibibytes.
pub(crate) fn parse_ps(text: &str) -> Vec<ProcessMemory> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?.parse().ok()?;
            let parent = fields.next()?.parse().ok()?;
            let kib: u64 = fields.next()?.parse().ok()?;
            let name = fields.collect::<Vec<_>>().join(" ");
            Some(ProcessMemory {
                pid,
                parent,
                name,
                resident: kib.saturating_mul(1024),
                private: None,
                private_resident: None,
            })
        })
        .collect()
}

/// The `kB` value of `name` in a `/proc` file such as `status` or `smaps_rollup`.
fn kib_field(text: &str, name: &str) -> Option<u64> {
    text.lines()
        .find(|line| line.starts_with(name))
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse().ok())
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
        // Kernel threads have no VmRSS line: they hold no user memory.
        let (Some(parent), Some(rss)) = (kib_field(&status, "PPid:"), kib_field(&status, "VmRSS:"))
        else {
            continue;
        };
        let name = status
            .lines()
            .find_map(|line| line.strip_prefix("Name:"))
            .map(|n| n.trim().to_owned())
            .unwrap_or_default();
        // PSS is readable for the user's own processes, which is all the app starts.
        let pss = std::fs::read_to_string(entry.path().join("smaps_rollup"))
            .ok()
            .and_then(|rollup| kib_field(&rollup, "Pss:"))
            .map(|kib| kib * 1024);
        found.push(ProcessMemory {
            pid,
            parent: u32::try_from(parent).unwrap_or(0),
            name,
            resident: rss * 1024,
            private: pss,
            private_resident: None,
        });
    }
    Some(found)
}

/// The figure PB-10 is judged on: the private sum where the system gives one, the resident
/// sum otherwise.
pub(crate) fn judged(total: Usage) -> u64 {
    total.private.unwrap_or(total.resident)
}

/// The peaks seen so far, shared between the sampling thread and the report.
#[derive(Default)]
pub(crate) struct MemoryPeaks(Mutex<Peaks>);

/// Peak bytes of each figure, how many samples succeeded, and the processes at the judged
/// figure's peak.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Peaks {
    pub(crate) host_resident: u64,
    pub(crate) total_resident: u64,
    pub(crate) host_private: Option<u64>,
    pub(crate) total_private: Option<u64>,
    pub(crate) total_private_resident: Option<u64>,
    pub(crate) samples: u32,
    /// The processes in the sample where the judged total peaked, largest first.
    pub(crate) breakdown: Vec<ProcessMemory>,
    judged_peak: u64,
    /// The judged total of every sample, in the order they were taken.
    judged_totals: Vec<u64>,
}

fn max_option(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

impl Peaks {
    /// Folds one sample's tree into the peaks.
    pub(crate) fn add(&mut self, sample: &Tree) {
        self.host_resident = self.host_resident.max(sample.host.resident);
        self.total_resident = self.total_resident.max(sample.total.resident);
        self.host_private = max_option(self.host_private, sample.host.private);
        self.total_private = max_option(self.total_private, sample.total.private);
        self.total_private_resident =
            max_option(self.total_private_resident, sample.total.private_resident);
        self.samples += 1;
        let judged = judged(sample.total);
        self.judged_totals.push(judged);
        if judged >= self.judged_peak {
            self.judged_peak = judged;
            let mut members = sample.members.clone();
            members.sort_by(|a, b| {
                b.private
                    .unwrap_or(b.resident)
                    .cmp(&a.private.unwrap_or(a.resident))
            });
            self.breakdown = members;
        }
    }

    /// The judged total's peak.
    pub(crate) fn judged_peak(&self) -> u64 {
        self.judged_peak
    }

    /// The median of the judged total over every sample, or `None` without one. It shows
    /// whether the peak lasted; PB-10 is judged on the peak.
    pub(crate) fn judged_median(&self) -> Option<u64> {
        let mut totals = self.judged_totals.clone();
        totals.sort_unstable();
        let upper = *totals.get(totals.len() / 2)?;
        if totals.len() % 2 == 1 {
            return Some(upper);
        }
        let lower = *totals.get(totals.len() / 2 - 1)?;
        Some(lower.midpoint(upper))
    }
}

impl MemoryPeaks {
    /// Takes one sample of this process and its descendants.
    pub(crate) fn sample(&self) {
        let Some(sample) =
            processes().and_then(|all| tree(&all.processes, std::process::id(), all.probe))
        else {
            return;
        };
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add(&sample);
    }

    /// The peaks so far.
    pub(crate) fn get(&self) -> Peaks {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, parent: u32, resident: u64, private: Option<u64>) -> ProcessMemory {
        ProcessMemory {
            pid,
            parent,
            name: format!("p{pid}"),
            resident,
            private,
            private_resident: private.map(|b| b / 2),
        }
    }

    #[test]
    fn pb_10_the_tree_counts_the_host_and_every_descendant() {
        let all = [
            p(1, 0, 1000, Some(900)),
            p(10, 1, 100, Some(80)), // the host
            p(11, 10, 50, Some(30)), // its web view's browser process
            p(12, 11, 25, Some(10)), // a renderer under that
            p(13, 1, 7, Some(5)),    // unrelated
            p(14, 13, 3, Some(1)),   // unrelated
        ];
        let tree = tree(&all, 10, None).unwrap();
        assert_eq!(tree.host.resident, 100);
        assert_eq!(tree.total.resident, 175);
        assert_eq!(tree.total.private, Some(120));
        assert_eq!(tree.total.private_resident, Some(40 + 15 + 5));
        assert_eq!(tree.members.len(), 3);
        assert_eq!(super::tree(&all, 99, None), None);
    }

    #[test]
    fn pb_10_the_probe_and_what_is_under_it_are_not_counted() {
        let named = |name: &str, process: ProcessMemory| ProcessMemory {
            name: name.to_owned(),
            ..process
        };
        let all = [
            named("sonarithm-desktop", p(10, 1, 100, Some(80))),
            named("msedgewebview2", p(11, 10, 50, Some(30))),
            named("powershell", p(20, 10, 90, Some(70))), // the probe
            named("conhost", p(21, 20, 9, Some(7))),      // the probe's console
            named("powershell", p(30, 10, 5, Some(3))),   // started by the app for itself
        ];
        let counted = tree(&all, 10, Some(20)).unwrap();
        assert_eq!(counted.total.private, Some(80 + 30 + 3));
        assert_eq!(counted.total.resident, 100 + 50 + 5);
        let mut pids: Vec<u32> = counted.members.iter().map(|m| m.pid).collect();
        pids.sort_unstable();
        assert_eq!(pids, [10, 11, 30]);
        // Without the probe's ID, both are in the sum.
        let everything = tree(&all, 10, None).unwrap();
        assert_eq!(everything.total.private, Some(80 + 30 + 70 + 7 + 3));
    }

    #[test]
    fn pb_10_a_missing_private_figure_makes_the_sum_unknown_and_the_resident_sum_judged() {
        let all = [p(10, 1, 100, Some(80)), p(11, 10, 50, None)];
        let tree = tree(&all, 10, None).unwrap();
        assert_eq!(tree.total.private, None);
        assert_eq!(judged(tree.total), 150);
    }

    #[test]
    fn pb_10_listings_parse_in_each_format() {
        let windows = "0|0|_Total|999|999|999\r\n10|4|sonarithm-desktop|104857600|52428800|41943040\r\n11|10|msedgewebview2#2|2000|1000|500\r\nbad row\r\n";
        let rows = parse_windows(windows);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "sonarithm-desktop");
        assert_eq!(rows[0].private, Some(52_428_800));
        assert_eq!(rows[0].private_resident, Some(41_943_040));
        let ps =
            "    1     0  1024 /sbin/launchd\n   10     1 20480 /Applications/SONARITHM.app/x y\n";
        let rows = parse_ps(ps);
        assert_eq!(rows[1].resident, 20480 * 1024);
        assert_eq!(rows[1].name, "/Applications/SONARITHM.app/x y");
        assert_eq!(rows[1].private, None);
        assert_eq!(kib_field("Name:\tx\nPss:   1234 kB\n", "Pss:"), Some(1234));
    }

    #[test]
    fn pb_10_peaks_keep_each_figure_and_the_breakdown_at_the_judged_peak() {
        let mut peaks = Peaks::default();
        let low = tree(
            &[p(10, 1, 300, Some(100)), p(11, 10, 50, Some(40))],
            10,
            None,
        )
        .unwrap();
        let high = tree(
            &[p(10, 1, 200, Some(150)), p(11, 10, 60, Some(90))],
            10,
            None,
        )
        .unwrap();
        peaks.add(&low);
        peaks.add(&high);
        assert_eq!(peaks.samples, 2);
        // Each figure is its own peak, from whichever sample had it.
        assert_eq!(peaks.total_resident, 350);
        assert_eq!(peaks.total_private, Some(240));
        assert_eq!(peaks.judged_peak(), 240);
        // The breakdown is the judged peak's sample, largest first.
        assert_eq!(
            peaks.breakdown.iter().map(|m| m.pid).collect::<Vec<_>>(),
            [10, 11]
        );
    }

    #[test]
    fn pb_10_the_median_is_the_middle_sample() {
        let mut peaks = Peaks::default();
        assert_eq!(peaks.judged_median(), None);
        let mut add = |private| {
            peaks.add(&tree(&[p(10, 1, 1000, Some(private))], 10, None).unwrap());
            peaks.judged_median()
        };
        assert_eq!(add(400), Some(400));
        assert_eq!(add(100), Some(250));
        // One high sample moves the peak and not the median.
        assert_eq!(add(900), Some(400));
        assert_eq!(peaks.judged_peak(), 900);
        assert_eq!(peaks.samples, 3);
    }

    #[test]
    fn pb_10_this_process_is_listed_and_the_probe_is_left_out() {
        // The OS listing works where the tests run, and finds this process.
        let all = processes().unwrap_or_default();
        assert_eq!(all.probe.is_none(), cfg!(target_os = "linux"));
        let found = tree(&all.processes, std::process::id(), all.probe);
        assert!(
            matches!(&found, Some(t) if t.host.resident > 0
                && t.members.iter().all(|m| Some(m.pid) != all.probe)),
            "{found:?}"
        );
    }
}
