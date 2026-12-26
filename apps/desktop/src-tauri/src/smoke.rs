// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The CI smoke test (B01-T03): `sonarithm-desktop --smoke <report.json>` opens the real
//! window with a temporary settings folder and the null audio device, and the UI's smoke
//! module (`src/smoke.ts`) checks the empty workspace, the protocol handshake and that a
//! 1 MB view arrives as binary under the CSP (F-042), and measures the cold start (PB-07,
//! B01-T07) from the host's start to an interactive workspace. The UI hands its results to
//! [`smoke_report`], which adds what only the host can see, writes the report and exits
//! with a failing status if any check failed.
//!
//! The PB-10 memory soak (B05-T07) is a longer smoke run: `--rows <n>` sizes the fixture
//! (1 000 000 for PB-10) and `--hold <seconds>` keeps the dataset open and explored that long
//! before the report; `--skip-dense` leaves out the PB-08 dense-layer check, to compare what
//! its million-point scene holds. Throughout the run the host samples the memory of itself and
//! of its web view's processes (`memory.rs`), and the report carries the peaks, the private
//! total PB-10 is judged on and the processes at its peak. Reported, not
//! enforced, like PB-07 to PB-09: the benchmarks log records the HW-01 runs.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, State};

use crate::memory::{MemoryPeaks, Peaks};
use crate::platform::Accelerators;

/// Rows in the fixture by default: an LTTB view of 45 000 of them is about 1 MB (3 columns ×
/// 8 bytes).
const ROWS: usize = 50_000;

/// The most rows `--rows` accepts: ten times PB-10's dataset.
const MAX_ROWS: usize = 10_000_000;

/// The longest `--hold`, in seconds: an hour.
const MAX_HOLD_SECONDS: u64 = 3600;

/// How often the host samples resident memory.
const SAMPLE_EVERY: Duration = Duration::from_secs(2);

/// PB-10: at most 500 MB resident with a 1M-row dataset open (12 §8).
const PB10_BUDGET_BYTES: u64 = 500 * 1000 * 1000;

/// A smoke run: where the report goes and the temporary folder it works in.
pub(crate) struct Smoke {
    report: PathBuf,
    dir: PathBuf,
    accelerators: Arc<AcceleratorState>,
    /// When the host started, in milliseconds since the Unix epoch: the cold start's origin
    /// (PB-07). It is read before the fixture is written, so the measurement includes that
    /// smoke-only work and is an upper bound.
    started_at_ms: u64,
    /// Rows in the fixture (`--rows`).
    rows: usize,
    /// How long the UI keeps the dataset open before reporting (`--hold`), in seconds.
    hold_seconds: u64,
    /// Whether to leave out the PB-08 dense-layer check (`--skip-dense`).
    skip_dense: bool,
    /// Resident memory peaks, sampled from the start (PB-10).
    memory: Arc<MemoryPeaks>,
}

/// The accelerator setting's outcome, recorded on the window's thread.
#[derive(Default)]
pub(crate) struct AcceleratorState(Mutex<Option<Accelerators>>);

impl AcceleratorState {
    pub(crate) fn record(&self, outcome: Accelerators) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(outcome);
    }

    fn get(&self) -> Option<Accelerators> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Smoke {
    /// `Some` when the command line asks for a smoke run; writes the fixture.
    pub(crate) fn from_args(args: impl Iterator<Item = String>) -> std::io::Result<Option<Self>> {
        let started_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            });
        let args: Vec<String> = args.collect();
        let Some(report) = args
            .iter()
            .position(|arg| arg == "--smoke")
            .and_then(|i| args.get(i + 1))
        else {
            return Ok(None);
        };
        let rows = number_after(&args, "--rows")?
            .map_or(ROWS, |n| usize::try_from(n).unwrap_or(MAX_ROWS))
            .clamp(1, MAX_ROWS);
        let hold_seconds = number_after(&args, "--hold")?
            .unwrap_or(0)
            .min(MAX_HOLD_SECONDS);
        let skip_dense = args.iter().any(|arg| arg == "--skip-dense");
        let dir = std::env::temp_dir().join(format!("sonarithm-smoke-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("config"))?;
        std::fs::write(dir.join("smoke.csv"), fixture(rows))?;
        let memory = Arc::new(MemoryPeaks::default());
        let sampler = Arc::clone(&memory);
        // Samples until the process exits with the report; only smoke runs start it.
        std::thread::Builder::new()
            .name("smoke-memory".to_owned())
            .spawn(move || {
                loop {
                    sampler.sample();
                    std::thread::sleep(SAMPLE_EVERY);
                }
            })?;
        Ok(Some(Self {
            report: PathBuf::from(report),
            dir,
            accelerators: Arc::default(),
            started_at_ms,
            rows,
            hold_seconds,
            skip_dense,
            memory,
        }))
    }

    /// The settings folder: empty, so the run starts from defaults.
    pub(crate) fn config_dir(&self) -> PathBuf {
        self.dir.join("config")
    }

    /// Where the window records the accelerator setting.
    pub(crate) fn accelerators(&self) -> Arc<AcceleratorState> {
        Arc::clone(&self.accelerators)
    }

    /// Tells the UI to run its smoke module, and where the fixture is.
    pub(crate) fn init_script(&self) -> String {
        let config = serde_json::json!({
            "dataset": self.dir.join("smoke.csv"),
            "rows": self.rows,
            "holdSeconds": self.hold_seconds,
            "skipDense": self.skip_dense,
            "startedAtMs": self.started_at_ms,
        });
        format!("window.__SONARITHM_SMOKE__ = {config};")
    }
}

/// The number after `flag` on the command line, if the flag is there.
fn number_after(args: &[String], flag: &str) -> std::io::Result<Option<u64>> {
    let Some(at) = args.iter().position(|arg| arg == flag) else {
        return Ok(None);
    };
    args.get(at + 1)
        .and_then(|value| value.parse().ok())
        .map(Some)
        .ok_or_else(|| {
            std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("{flag} needs a whole number"),
            )
        })
}

/// `x,y` rows: a slow sine, so every view has shape.
fn fixture(rows: usize) -> String {
    let mut csv = String::from("x,y\n");
    for i in 0..rows {
        #[expect(
            clippy::cast_precision_loss,
            reason = "row indices stay far below 2^52"
        )]
        let x = i as f64;
        let _ = writeln!(csv, "{x},{:.6}", (x / 500.0).sin());
    }
    csv
}

/// Receives the UI's results, adds the host's, writes the report and exits: status 0 when
/// every check passed.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri passes command arguments by value"
)]
pub(crate) fn smoke_report(
    app: AppHandle,
    smoke: State<'_, Option<Smoke>>,
    results: serde_json::Value,
) -> Result<(), String> {
    let Some(smoke) = smoke.inner() else {
        return Err("Not a smoke run.".to_owned());
    };
    let accelerators = smoke.accelerators.get();
    // One last sample, so a short run still has one.
    smoke.memory.sample();
    let mut report = build_report(&results, accelerators);
    report["memory"] = memory_report(&smoke.memory.get(), smoke.rows, smoke.hold_seconds);
    let ok = report["ok"] == true;
    let text = serde_json::to_string_pretty(&report).map_err(|err| err.to_string())?;
    std::fs::write(&smoke.report, text).map_err(|err| err.to_string())?;
    remove(&smoke.dir);
    app.exit(i32::from(!ok));
    Ok(())
}

/// The report: the UI's checks, the host's facts and the verdict.
fn build_report(ui: &serde_json::Value, accelerators: Option<Accelerators>) -> serde_json::Value {
    // Keyboard §12.3: on WebView2 the setting must read back as off.
    let accelerators_ok = match accelerators {
        Some(Accelerators::Disabled) => true,
        Some(Accelerators::None) => !cfg!(windows),
        Some(Accelerators::Failed) | None => false,
    };
    let ui_ok = ui["ok"] == true;
    serde_json::json!({
        "ok": ui_ok && accelerators_ok,
        "ui": ui,
        "host": {
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "tauri": tauri::VERSION,
            "webview": tauri::webview_version().unwrap_or_default(),
            "browserAccelerators": accelerators,
        },
    })
}

/// How many processes the report lists at the peak, largest first.
const BREAKDOWN: usize = 8;

/// The report's memory section (PB-10). PB-10 counts the whole application, the web view's
/// processes included, and is judged on its private memory: private bytes on Windows, PSS on
/// Linux, the resident size on macOS where `ps` gives nothing private (12 §8, decided
/// 2026-12-06). The working-set totals, which count shared pages once per process, stay in
/// the report beside it (F-231). The median of the judged total, over every sample of the
/// run, shows whether the peak lasted; `medianIncludesStartUp` says that these start with the
/// app, before the dataset is open, so it can be below the median of the hold. `probeExcluded` marks the reports that leave out the
/// process that takes the samples; earlier ones counted it.
fn memory_report(peaks: &Peaks, rows: usize, hold_seconds: u64) -> serde_json::Value {
    let judged = peaks.judged_peak();
    let breakdown: Vec<serde_json::Value> = peaks
        .breakdown
        .iter()
        .take(BREAKDOWN)
        .map(|process| {
            serde_json::json!({
                "name": process.name,
                "residentBytes": process.resident,
                "privateBytes": process.private,
                "privateResidentBytes": process.private_resident,
            })
        })
        .collect();
    serde_json::json!({
        "rows": rows,
        "holdSeconds": hold_seconds,
        "samples": peaks.samples,
        "hostPeakBytes": peaks.host_resident,
        "totalPeakBytes": peaks.total_resident,
        "hostPrivatePeakBytes": peaks.host_private,
        "totalPrivatePeakBytes": peaks.total_private,
        "totalPrivateResidentPeakBytes": peaks.total_private_resident,
        "judgedOn": if peaks.total_private.is_some() { "private" } else { "resident" },
        "judgedPeakBytes": judged,
        "judgedMedianBytes": peaks.judged_median(),
        "medianIncludesStartUp": true,
        "probeExcluded": true,
        "budgetBytes": PB10_BUDGET_BYTES,
        "withinBudget": peaks.samples > 0 && judged <= PB10_BUDGET_BYTES,
        "breakdownAtPeak": breakdown,
    })
}

fn remove(dir: &Path) {
    // Best effort: the folder is under the system's temporary directory.
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pb_10_rows_and_hold_come_from_the_command_line() {
        let args = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let given = args(&[
            "app", "--smoke", "r.json", "--rows", "1000000", "--hold", "60",
        ]);
        assert_eq!(number_after(&given, "--rows").unwrap(), Some(1_000_000));
        assert_eq!(number_after(&given, "--hold").unwrap(), Some(60));
        assert_eq!(number_after(&args(&["app"]), "--rows").unwrap(), None);
        assert!(number_after(&args(&["app", "--rows", "many"]), "--rows").is_err());
        assert!(number_after(&args(&["app", "--rows"]), "--rows").is_err());
    }

    fn sample(host: (u64, u64), child: (u64, u64)) -> crate::memory::Tree {
        let process = |pid, parent, (resident, private): (u64, u64)| crate::memory::ProcessMemory {
            pid,
            parent,
            name: format!("p{pid}"),
            resident,
            private: Some(private),
            private_resident: Some(private),
        };
        crate::memory::tree(&[process(10, 1, host), process(11, 10, child)], 10, None).unwrap()
    }

    #[test]
    fn pb_10_the_report_judges_the_whole_app_on_private_memory_and_keeps_the_working_sets() {
        let mut peaks = Peaks::default();
        // Working sets of 750 MB, private memory of 450 MB: within the budget.
        peaks.add(&sample(
            (100_000_000, 80_000_000),
            (650_000_000, 370_000_000),
        ));
        let report = memory_report(&peaks, 1_000_000, 60);
        assert_eq!(report["judgedOn"], "private");
        assert_eq!(report["judgedPeakBytes"], 450_000_000);
        assert_eq!(report["judgedMedianBytes"], 450_000_000);
        assert_eq!(report["medianIncludesStartUp"], true);
        assert_eq!(report["samples"], 1);
        assert_eq!(report["probeExcluded"], true);
        assert_eq!(report["totalPeakBytes"], 750_000_000);
        assert_eq!(report["withinBudget"], true);
        assert_eq!(report["breakdownAtPeak"][0]["name"], "p11");
        // Private memory over the budget fails, whatever the working sets.
        peaks.add(&sample(
            (100_000_000, 90_000_000),
            (500_000_000, 450_000_000),
        ));
        let report = memory_report(&peaks, 1_000_000, 60);
        assert_eq!(report["withinBudget"], false);
        // The peak is judged, the median only reported.
        assert_eq!(report["judgedPeakBytes"], 540_000_000);
        assert_eq!(report["judgedMedianBytes"], 495_000_000);
        assert_eq!(report["samples"], 2);
        // No sample is no evidence.
        assert_eq!(
            memory_report(&Peaks::default(), 1_000_000, 60)["withinBudget"],
            false
        );
    }

    #[test]
    fn no_flag_no_smoke_run() {
        let run = Smoke::from_args(["sonarithm-desktop".to_owned()].into_iter());
        assert!(matches!(run, Ok(None)));
    }

    #[test]
    fn the_fixture_has_a_header_and_every_row() {
        let csv = fixture(3);
        assert_eq!(csv.lines().count(), 4);
        assert!(csv.starts_with("x,y\n0,0.000000\n"));
    }

    #[test]
    fn kb_04_a_failed_accelerator_setting_fails_the_run() {
        let ui = serde_json::json!({ "ok": true });
        assert_eq!(build_report(&ui, Some(Accelerators::Failed))["ok"], false);
        assert_eq!(build_report(&ui, None)["ok"], false);
        assert_eq!(build_report(&ui, Some(Accelerators::Disabled))["ok"], true);
    }

    #[test]
    fn a_failed_ui_check_fails_the_run() {
        let ui = serde_json::json!({ "ok": false });
        assert_eq!(build_report(&ui, Some(Accelerators::Disabled))["ok"], false);
    }
}
