// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Autosaves of unsaved work and what a crash leaves of them (RFC-0002 §8, §15).
//!
//! Each running session writes to its own folder, `autosave/session-<k>/`, and holds a
//! lock on a file in it. The operating system releases the lock when the process ends,
//! however it ends, so a locked folder belongs to a running copy of the app and an
//! unlocked one was left by a session that did not end cleanly.
//!
//! [`Autosaver`] writes them on a thread of its own: at once when the last autosave is
//! old enough, and otherwise when it becomes so. It never runs on the audio thread.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::codes;
use crate::ipc::IpcError;
use crate::project::{self, EXTENSION, Project};

/// The shortest gap between two autosaves (RFC-0002 §8).
pub(crate) const AUTOSAVE_GAP: Duration = Duration::from_secs(30);

/// The most autosaves the running session keeps.
pub const AUTOSAVES_KEPT: usize = 5;

/// The running session's size budget. TODO(verify): B05-T07's soak sets it (RFC-0002 §8).
pub const AUTOSAVE_BUDGET: u64 = 2 << 30;

/// The file a running session keeps locked in its folder.
const LOCK: &str = "session.lock";
/// What a session's folder name starts with; its number follows.
const SESSION: &str = "session-";
/// What an autosave's file name starts with; its number follows.
const SAVE: &str = "autosave-";
/// The number of the "session" whose autosaves lie in the autosave folder itself, as every
/// version before RFC-0002 §15 wrote them.
const LOOSE: u64 = 0;

/// One autosave on disk.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Autosave {
    /// Its number. In [`Autosaves::list`], higher is newer; in [`Autosaves::earlier`], the
    /// number of the session that left it.
    pub id: u64,
    /// The file system's modification time, seconds since 1970.
    pub modified_s: f64,
}

/// The autosave of an earlier session, held so that no other copy of the app can delete it
/// meanwhile.
#[derive(Debug)]
pub struct Earlier {
    /// The bundle.
    pub path: PathBuf,
    dir: PathBuf,
    lock: File,
}

/// The running session's folder; the lock lasts as long as this.
#[derive(Debug)]
struct Session {
    number: u64,
    dir: PathBuf,
    lock: File,
}

/// The autosave folder: the running session's autosaves, and those of earlier sessions
/// that did not end cleanly.
#[derive(Debug)]
pub struct Autosaves {
    root: PathBuf,
    budget: u64,
    /// Made by the first write.
    session: Option<Session>,
}

impl Autosaves {
    /// The autosaves under `root` (the app-data folder's `autosave/`).
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            budget: AUTOSAVE_BUDGET,
            session: None,
        }
    }

    /// The same with another size budget (tests).
    #[must_use]
    pub fn with_budget(mut self, budget: u64) -> Self {
        self.budget = budget;
        self
    }

    /// The running session's autosaves, newest first.
    #[must_use]
    pub fn list(&self) -> Vec<Autosave> {
        self.session
            .as_ref()
            .map(|session| saves(&session.dir))
            .unwrap_or_default()
    }

    /// Writes a new autosave of the running session and prunes that session's to
    /// [`AUTOSAVES_KEPT`] and the size budget.
    ///
    /// # Errors
    ///
    /// The file system's error, in words.
    pub fn write(&mut self, bytes: &[u8]) -> Result<u64, String> {
        let dir = self.claim()?;
        let id = saves(&dir).first().map_or(1, |newest| newest.id + 1);
        crate::settings::write_atomically(&save_path(&dir, id), bytes, None)?;
        let mut kept = 0_usize;
        let mut size = 0_u64;
        for autosave in saves(&dir) {
            let path = save_path(&dir, autosave.id);
            let len = std::fs::metadata(&path).map_or(0, |m| m.len());
            // The newest always stays, even alone over the budget.
            if autosave.id != id && (kept >= AUTOSAVES_KEPT || size + len > self.budget) {
                let _ = std::fs::remove_file(path);
            } else {
                kept += 1;
                size += len;
            }
        }
        Ok(id)
    }

    /// Deletes the running session's autosaves but `id`.
    fn keep_only(&self, id: u64) {
        if let Some(session) = &self.session {
            remove_saves(&session.dir, Some(id));
        }
    }

    /// Deletes the running session's autosaves, and nobody else's.
    pub fn discard(&mut self) {
        if let Some(session) = self.session.take() {
            clear(&session.dir, session.lock);
        }
    }

    /// The newest autosave of each earlier session that did not end cleanly, newest first.
    /// Older ones of the same session are deleted. A session that is still running, in this
    /// or another copy of the app, is left out.
    #[must_use]
    pub fn earlier(&self) -> Vec<Autosave> {
        let mut found = Vec::new();
        for (number, dir) in self.earlier_dirs() {
            let Some(lock) = hold(&dir) else { continue };
            let Some(newest) = saves(&dir).into_iter().next() else {
                // It crashed before it wrote anything.
                clear(&dir, lock);
                continue;
            };
            remove_saves(&dir, Some(newest.id));
            found.push(Autosave {
                id: number,
                modified_s: newest.modified_s,
            });
        }
        found.sort_by(|a, b| b.modified_s.total_cmp(&a.modified_s).then(b.id.cmp(&a.id)));
        found
    }

    /// The autosave [`Autosaves::earlier`] listed as `id`, unless it has gone or its folder
    /// is in use by another copy of the app.
    #[must_use]
    pub fn open_earlier(&self, id: u64) -> Option<Earlier> {
        let (_, dir) = self
            .earlier_dirs()
            .into_iter()
            .find(|(number, _)| *number == id)?;
        let lock = hold(&dir)?;
        let newest = saves(&dir).into_iter().next()?;
        Some(Earlier {
            path: save_path(&dir, newest.id),
            dir,
            lock,
        })
    }

    /// Deletes what every earlier session left.
    pub fn discard_earlier(&self) {
        for (_, dir) in self.earlier_dirs() {
            if let Some(lock) = hold(&dir) {
                clear(&dir, lock);
            }
        }
    }

    /// The folders of every session but the running one.
    fn earlier_dirs(&self) -> Vec<(u64, PathBuf)> {
        let own = self.session.as_ref().map(|session| session.number);
        let mut dirs: Vec<(u64, PathBuf)> = sessions(&self.root)
            .into_iter()
            .filter(|(number, _)| Some(*number) != own)
            .collect();
        if !saves(&self.root).is_empty() {
            dirs.push((LOOSE, self.root.clone()));
        }
        dirs
    }

    /// The running session's folder, made and locked on first use.
    fn claim(&mut self) -> Result<PathBuf, String> {
        if let Some(session) = &self.session {
            return Ok(session.dir.clone());
        }
        std::fs::create_dir_all(&self.root).map_err(|err| err.to_string())?;
        let mut number = sessions(&self.root)
            .iter()
            .map(|(number, _)| *number)
            .max()
            .unwrap_or(LOOSE);
        // Another copy of the app may take the same number at the same moment; the folder
        // is made by one of them only, and the other goes on to the next number.
        for _ in 0..100 {
            number += 1;
            let dir = self.root.join(format!("{SESSION}{number}"));
            match std::fs::create_dir(&dir) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(err) => return Err(err.to_string()),
            }
            if let Some(lock) = hold(&dir) {
                self.session = Some(Session {
                    number,
                    dir: dir.clone(),
                    lock,
                });
                return Ok(dir);
            }
        }
        Err("no autosave folder could be locked".to_owned())
    }
}

impl Earlier {
    /// Deletes what that session left: its work now lives elsewhere.
    pub fn discard(self) {
        clear(&self.dir, self.lock);
    }
}

fn save_path(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("{SAVE}{id}.{EXTENSION}"))
}

/// The sessions' folders in `root`, with their numbers.
fn sessions(root: &Path) -> Vec<(u64, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let number = entry
                .file_name()
                .to_string_lossy()
                .strip_prefix(SESSION)?
                .parse()
                .ok()?;
            let dir = entry.path();
            dir.is_dir().then_some((number, dir))
        })
        .collect()
}

/// The autosaves in `dir`, newest first.
fn saves(dir: &Path) -> Vec<Autosave> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let suffix = format!(".{EXTENSION}");
    let mut found: Vec<Autosave> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let id = entry
                .file_name()
                .to_string_lossy()
                .strip_prefix(SAVE)?
                .strip_suffix(&suffix)?
                .parse()
                .ok()?;
            let modified_s = entry
                .metadata()
                .ok()?
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs_f64();
            Some(Autosave { id, modified_s })
        })
        .collect();
    found.sort_by_key(|autosave| std::cmp::Reverse(autosave.id));
    found
}

/// Deletes the autosaves in `dir` but `keep`, with temporary files a crash left.
fn remove_saves(dir: &Path, keep: Option<u64>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let keep = keep.map(|id| save_path(dir, id));
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with(SAVE)
            && keep.as_ref() != Some(&path)
            && path.is_file()
        {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Locks `dir` for this copy of the app. `None` when another copy holds it, when it has
/// gone, or when the file system cannot lock: nothing is offered or deleted without a lock.
fn hold(dir: &Path) -> Option<File> {
    let path = dir.join(LOCK);
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .ok()?;
    file.try_lock().ok()?;
    // Another copy may have deleted the folder's files between the two steps.
    path.is_file().then_some(file)
}

/// Deletes what the session in `dir` left. The lock file goes while it is still held, so
/// no other copy can take the folder for a session that crashed.
fn clear(dir: &Path, lock: File) {
    remove_saves(dir, None);
    let _ = std::fs::remove_file(dir.join(LOCK));
    drop(lock);
    // Fails, as it should, for a folder that holds anything else.
    let _ = std::fs::remove_dir(dir);
}

/// What the thread that writes autosaves waits for.
#[derive(Debug, Default)]
struct State {
    /// The session as the last change left it, not yet autosaved.
    pending: Option<Project>,
    /// Whether the next autosave written replaces every older one of this session: they hold
    /// data that the user has closed since.
    alone: bool,
    /// When the last autosave was written or tried.
    last: Option<Instant>,
    stop: bool,
}

#[derive(Debug)]
struct Shared {
    /// Always locked before `state`, so a discard waits for a write in progress and no
    /// older snapshot is written after it.
    saves: Mutex<Autosaves>,
    state: Mutex<State>,
    wake: Condvar,
    gap: Duration,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    /// Writes the pending snapshot, if there is one. `false` when it could not be written:
    /// it then waits for the next try, unless a newer one has come.
    fn write_pending(&self) -> bool {
        let mut saves = locked(&self.saves);
        let (pending, alone) = {
            let mut state = locked(&self.state);
            (state.pending.take(), std::mem::take(&mut state.alone))
        };
        let Some(mut project) = pending else {
            return true;
        };
        // The links of unavailable data start from the folder the autosave lies in.
        let written = saves.claim().ok().and_then(|dir| {
            let bytes = project::fill_fingerprints(&mut project)
                .and_then(|()| project::write(&project, &save_path(&dir, 0), true))
                .ok()?;
            saves.write(&bytes).ok()
        });
        // The older ones go only once this one is there, so there is always one to recover.
        if alone && let Some(id) = written {
            saves.keep_only(id);
        }
        let mut state = locked(&self.state);
        // A `replace` that came during this write is not made to wait for the gap.
        if !state.alone {
            state.last = Some(Instant::now());
        }
        if written.is_none() {
            state.alone |= alone;
            if state.pending.is_none() {
                state.pending = Some(project);
            }
        }
        written.is_some()
    }

    fn run(&self) {
        let mut state = locked(&self.state);
        while !state.stop {
            let due = state.pending.as_ref().map(|_| {
                state
                    .last
                    .map_or(Duration::ZERO, |at| self.gap.saturating_sub(at.elapsed()))
            });
            state = match due {
                None => self
                    .wake
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner),
                Some(wait) if wait.is_zero() => {
                    drop(state);
                    self.write_pending();
                    locked(&self.state)
                }
                Some(wait) => {
                    self.wake
                        .wait_timeout(state, wait)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
            };
        }
    }
}

/// Writes the session's autosaves on its own thread. Dropped without
/// [`Autosaver::discard`], it leaves them, as a crash does.
#[derive(Debug)]
pub(crate) struct Autosaver {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Autosaver {
    /// Starts the thread, with autosaves under `root` at least `gap` apart.
    ///
    /// # Errors
    ///
    /// `SNR-APP-007` if the thread cannot start.
    pub(crate) fn spawn(root: PathBuf, gap: Duration) -> Result<Self, IpcError> {
        let shared = Arc::new(Shared {
            saves: Mutex::new(Autosaves::new(root)),
            state: Mutex::default(),
            wake: Condvar::new(),
            gap,
        });
        let worker = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("sonarithm-autosave".to_owned())
            .spawn(move || worker.run())
            .map_err(|err| {
                IpcError::new(
                    &codes::CONTROL_THREAD,
                    format!("The autosave thread could not start: {err}."),
                )
            })?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// The session changed: `project` is autosaved when due.
    pub(crate) fn record(&self, project: Project) {
        locked(&self.shared.state).pending = Some(project);
        self.shared.wake.notify_one();
    }

    /// Autosaves `project` at once, on the thread, and then deletes the session's older
    /// autosaves, which hold data that has been closed. One that cannot be written is tried
    /// again when due, and the older ones stay until then.
    pub(crate) fn replace(&self, project: Project) {
        let mut state = locked(&self.shared.state);
        state.pending = Some(project);
        state.alone = true;
        state.last = None;
        drop(state);
        self.shared.wake.notify_one();
    }

    /// Writes what is not yet autosaved, now; `false` if it could not be written.
    pub(crate) fn flush(&self) -> bool {
        self.shared.write_pending()
    }

    /// Forgets the running session's autosaves, written or not.
    pub(crate) fn discard(&self) {
        let mut saves = locked(&self.shared.saves);
        let mut state = locked(&self.shared.state);
        state.pending = None;
        state.alone = false;
        drop(state);
        saves.discard();
    }

    /// As [`Autosaves::earlier`].
    pub(crate) fn earlier(&self) -> Vec<Autosave> {
        locked(&self.shared.saves).earlier()
    }

    /// As [`Autosaves::open_earlier`].
    pub(crate) fn open_earlier(&self, id: u64) -> Option<Earlier> {
        locked(&self.shared.saves).open_earlier(id)
    }

    /// As [`Autosaves::discard_earlier`].
    pub(crate) fn discard_earlier(&self) {
        locked(&self.shared.saves).discard_earlier();
    }
}

impl Drop for Autosaver {
    fn drop(&mut self) {
        locked(&self.shared.state).stop = true;
        self.shared.wake.notify_one();
        if let Some(thread) = self.thread.take() {
            // A write in progress finishes; nothing new starts.
            let _ = thread.join();
        }
    }
}
