# RFC 0002: Project format v1 (`.sonarithm` bundles)

> **Status:** **Accepted** on 2026-10-21 by the coordinator under the owner's delegation of contract approvals, with the three proposed answers to the unresolved questions and two conditions added (linked-data safety, §4; memory, §6). The 7-day final comment period was waived by the coordinator under the same delegation (fast-track, sole maintainer, no other participants). Outcome recorded in [ADR-0018](../decisions/0018-project-format-v1.md). **Amended** on 2026-11-01 (format 1.1: function datasets and unknown storages, §12) on 2026-11-26 (fingerprints computed by another build, §13; format 1.2, §14) and on 2026-12-26 (each dataset keeps its storage, and earlier sessions' autosaves are kept, §15), all approved by the coordinator. **Author(s):** project lead (drafted by an AI coding agent, Claude Code, for review by the coordinator under the owner's delegation).
> **Related:** [RFC process](README.md) · [12 §4 project file format](../architecture/12-cross-cutting-concerns.md#4-project-file-format) · [09 §5 persistence](../architecture/09-desktop-app.md#5-persistence) · [ADR-0013](../decisions/0013-determinism-and-provenance.md) · [ADR-0012](../decisions/0012-privacy-and-telemetry.md) · [ADR-0017](../decisions/0017-ipc-protocol-v1.md)

| Field | Value |
|---|---|
| RFC | 0002 |
| Start date | 2026-10-21 |
| RFC PR | Opened with this file (branch `docs/rfc-0002-project-format`) |
| Affects | Persisted formats (the project bundle); IPC protocol (additive commands) |
| Phase | B05 (task B05-T04, [#236](https://github.com/DuhItzAniket/SONARITHM/issues/236)) |
| Related ADR(s) | [ADR-0018](../decisions/0018-project-format-v1.md) records the outcome |
| Supersedes | none |

## Summary

This RFC fixes version 1 of the `.sonarithm` project bundle sketched in [12 §4](../architecture/12-cross-cutting-concerns.md#4-project-file-format): a ZIP container with a manifest that lists every member with its SHA-256, the project's specs, embedded data snapshots as Parquet or links to data files with fingerprints, and folders reserved for profiles, annotations and render manifests. It pins down the manifest schema, the version and migration rules, what a reader refuses (zip-slip, size bombs, tampered members, newer major versions), what a writer never writes (absolute paths, secrets, timestamps), byte-identical writing, and autosave with crash recovery. It also adds the project commands to the IPC protocol (additive under ADR-0017 §5).

## Motivation

B05 lets desktop users save their work: the data they opened, the specs they edited and the renders they made. A project file outlives the app version that wrote it, is shared between people and machines, and is opened from untrusted sources, so it is a contract (AGENTS.md rule 11; [rfcs/README §1](README.md#1-when-an-rfc-is-required), persisted formats). 12 §4 gives the layout but leaves open:

- the manifest's fields and how a reader checks members against it;
- how linked data is recorded without absolute paths (rule 9, ADR-0012);
- what makes the format reproducible: the same project content should give the same bytes, so projects can be hashed, diffed and cited (ADR-0013);
- how a reader defends against crafted files (12 §6: zip-slip, size and time budgets);
- how versions and migrations work, and what a v1 reader does with members it does not know;
- where autosaves go and how recovery is offered (FR-110, NFR-11).

Doing nothing means B05-T04 would make these choices silently in code.

## Guide-level explanation

A desktop user chooses **Save** and gets one file, `temperatures.sonarithm`. It holds the spec they edited and a snapshot of the data, so it plays and renders the same anywhere, without the original CSV. For a large dataset they can choose **Link data instead of copying**: the project then records where the file is, relative to the project, and its fingerprint; if the file is missing or has changed when the project is opened, they hear and read a warning naming the dataset, and the rest of the project opens.

Opening a project from someone else is safe: SONARITHM checks every member against the manifest before using it, refuses anything that tries to write outside the project or claims to be bigger than allowed, and never runs code from a project.

If SONARITHM crashes, the next start offers the last autosave ("Recover unsaved work from 14:05?"; the time comes from the file system, not the file). Recovering opens it as an unsaved project; declining deletes the autosaves.

Programmatically, through the IPC protocol of ADR-0017:

```json
{ "command": "project_save_as", "args": { "path": "C:/Users/me/Documents/temperatures.sonarithm", "embedData": true } }
{ "command": "project_open", "args": { "path": "C:/Users/me/Documents/temperatures.sonarithm" } }
```

## Reference-level explanation

### 1. Container

- A ZIP file (PKWARE APPNOTE 6.3.x subset) with the extension `.sonarithm` and the media type `application/vnd.sonarithm.project+zip` (not registered; used in the desktop file association only).
- Members are **stored** (no compression) when they are Parquet, and **deflated** when they are JSON, as 12 §4 says.
- No ZIP64 in v1 writers; readers accept ZIP64 only within the size limits of §6. No encryption, no multi-disk archives, no symbolic links.

### 2. Members

| Path | Required | Content |
|---|---|---|
| `manifest.json` | Yes, first member | §3 |
| `specs/<spec-id>.json` | At least one | A spec as UTF-8 JSON text, exactly as the user last saved it (not re-serialized), so editor formatting and comments-free key order survive |
| `data/<dataset-id>.parquet` | One per embedded dataset | A snapshot of the dataset's primary table as written by `sonarithm_data::write_parquet`: `snr.*` field metadata and the canonical provenance columns (03 §4) |
| `profiles/project-profile.json` | No | Per-project overrides (B03-T08 defines its schema). Reserved in v1: kept byte for byte when present |
| `annotations/<dataset-id>.json` | No | User notes and the PLOTSONA corrections log (C01). Reserved in v1: kept byte for byte |
| `renders/<name>.render.json` | No | Render manifests of exports made from the project (B05-T05); audio files stay outside the project |

IDs in paths match `^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$`. Dataset IDs are the IDs specs use in `{"kind": "dataset", "id": "d1"}` sources.

### 3. The manifest

```json
{
  "format": "sonarithm-project",
  "formatVersion": "1.0",
  "generator": { "name": "sonarithm", "version": "0.5.0-beta" },
  "name": "Temperatures",
  "specs": [
    { "id": "main", "path": "specs/main.json" }
  ],
  "activeSpec": "main",
  "datasets": [
    { "id": "d1", "name": "temps.csv", "storage": "embedded", "path": "data/d1.parquet",
      "fingerprint": "sha256:9f2c…", "rows": 365 },
    { "id": "d2", "name": "sensor.parquet", "storage": "linked", "link": "../raw/sensor.parquet",
      "fingerprint": "sha256:41ab…", "rows": 1048576 }
  ],
  "members": [
    { "path": "data/d1.parquet", "bytes": 18234, "sha256": "4c1d…" },
    { "path": "specs/main.json", "bytes": 912, "sha256": "a7e0…" }
  ]
}
```

| Field | Type | Rule |
|---|---|---|
| `format` | string | Always `sonarithm-project` |
| `formatVersion` | string `MAJOR.MINOR` | `1.0` for this RFC |
| `generator` | object | The writing software's name and version, for bug reports. Not used to decide anything |
| `name` | string | Display name, 1–200 characters. A name taken from the project's file follows the file on Save as (§15) |
| `specs` | array | Each spec member, in the order the user sees them |
| `activeSpec` | string | The ID of the spec that opens first; must be in `specs` |
| `datasets` | array | Each dataset. `name` is the original file name only (no directories). `storage` is `embedded` (with `path`) or `linked` (with `link`). `fingerprint` is the `sonarithm_data` table fingerprint of the primary table (A04-T09). `rows` is informational |
| `members` | array | Every member except `manifest.json`, sorted by `path`, with its byte length and lowercase hex SHA-256 |

The manifest is JSON with sorted object keys and no insignificant whitespace (RFC 8785 canonical form, as the spec hash uses), so it is byte-stable. Unknown manifest fields are refused in a reader of the same major version and ignored in a reader of an older minor version (§5).

**No timestamps** (resolved question 1). The manifest has no `created` or `modified` field: the file system keeps those times, timestamps would make every re-save differ in bytes (ADR-0013), and they reveal when someone worked (ADR-0012). 12 §4 is updated to match.

### 4. Linked data and paths

- `link` is a relative path from the project file's folder to the data file, with `/` separators. A writer computes it; if no relative path exists (another drive on Windows), the writer refuses with `SNR-APP-033` and the hint to embed the data.
- A writer never writes an absolute path, a drive letter, a UNC path, a home-directory shorthand or a URL anywhere in the bundle. It checks the specs too: a spec whose `file` source names an absolute path is refused with `SNR-APP-033` and the hint to open the file as a dataset and refer to it by ID.
- On open, a missing linked file or a fingerprint mismatch is a warning (`SNR-APP-034`) naming the dataset by its file name only, never a directory (resolved question 3); the dataset is then unavailable and specs that use it report `SNR-COMP-026` when compiled.

**Linked-data safety** (acceptance condition A). A shared project chooses its own `link`, so `../../` can point anywhere the user can read. On open, before reading a linked file, the reader:

1. resolves the link against the project's folder and canonicalises it (symbolic links followed);
2. requires a regular file with a data extension A04 reads (`.csv`, `.tsv`, `.json`, `.ndjson`, `.parquet`, `.arrow`, `.xlsx`, `.ods`); a directory, device, pipe, socket or any other extension is refused with `SNR-APP-034`, without opening it;
3. reads it with A04's reader limits (`Limits::DEFAULT`);
4. compares its fingerprint with the manifest's before anything else sees the data: on a mismatch the dataset stays unavailable and is never shown, analysed, compiled or embedded on a later save; the warning names the file.

Tests cover a link to a non-data file, to a device path (`/dev/zero`, `NUL`), to a directory, and a symbolic link whose target is not allowed (where the OS lets the test create one).

### 5. Versions and migrations

- A reader refuses a newer **major** version (`SNR-APP-031`, "made by a newer SONARITHM").
- A reader of version 1.x opens a newer **minor** version 1.y, ignores manifest fields it does not know, and warns (`SNR-APP-035`) that saving will write version 1.x and drop them.
- Older versions are migrated explicitly, one step at a time, as settings and specs are (`migrate_v<N>_to_v<N+1>`). Version 1 is the first, so v1 has no migrations; the framework and its test harness land with it.
- Members under unknown top-level folders are ignored with `SNR-APP-035` and not written back. The reserved folders of §2 are kept byte for byte.

### 6. Reading untrusted bundles

A reader:

1. Refuses member names that are absolute, contain `..`, `\`, a drive letter, a NUL or a control character, or lie outside the folders of §2 (zip-slip, `SNR-APP-032`). It never writes members to disk; it reads them into memory.
2. Applies limits: at most 10 000 members; at most 64 MiB per JSON member; at most 2 GiB uncompressed in total, A04's limit for one input, so a project never opens more than its files could directly; a compression ratio of at most 100:1 per deflated member. It stops reading a member as soon as it exceeds its declared size. Over a limit: `SNR-APP-032`. Each embedded table also meets A04's `Limits` (rows, fields, cells). The limits are adjustable for trusted files.

   **Memory** (acceptance condition B). The total limit must not mean holding it in RAM on a 16 GB laptop. Stored (uncompressed) Parquet members are read in place: the reader takes the member's offset and length from the ZIP directory and hands the Parquet decoder a bounded file-slice reader, so the member's bytes are never buffered whole; only the decoded table is in memory, as for a Parquet file opened directly. This needs a data-layer entry point that reads Parquet from a seekable source (A04's reader copies its input into memory today); B05-T04 adds it. Deflated members are JSON and at most 64 MiB each. A Parquet member that is not stored (a hand-made bundle) is refused with `SNR-APP-032`, since deflate cannot be read in place.
3. Checks every member listed in the manifest against its length and SHA-256 before parsing it; a mismatch or a listed member that is missing refuses the project (`SNR-APP-032`, "damaged or altered"). Members not listed are ignored.
4. Parses specs with `sonarithm-spec` (diagnostics reported, never fatal to opening) and embedded data with A04's Parquet reader and its limits.

A fuzz target (`project_open`) runs the reader on arbitrary bytes in `nightly.yml`.

### 7. Writing

- Members in a fixed order: `manifest.json`, then the other members sorted by path.
- Every ZIP entry has the DOS epoch timestamp (1980-01-01 00:00:00), no extra fields, no comments, and fixed permissions; deflate at level 6.
- The same project content therefore gives the same bytes with the same build ("a saved project reopens bit-identically": open, then save without changes, gives an identical file). Parquet writer and deflate versions can change bytes between builds; the content round trip (specs byte for byte, data equal by fingerprint) holds across builds.
- Saving is crash-safe: the writer writes `<file>.tmp` in the same folder, flushes it, then renames it over the target, as the settings store does (B01-T01).
- No secrets: the format has no field for credentials, and stream sources (B06) store only a URL without its user-info part.

### 8. Autosave and crash recovery

- While a project has unsaved changes, the app core writes an autosave bundle to `<app-data>/autosave/` after each change, at most once every 30 s, keeping the last 5 (`autosave-<n>.sonarithm`, `n` counting up) (resolved question 2). Autosaves embed all data, so a recovery never depends on a linked file.
- The autosave folder has a total size budget: when a new autosave would exceed it, the oldest are deleted first, and if one autosave alone exceeds it, the app keeps only that newest one and says so in the status log. The budget is TODO(verify): B05-T07's memory and disk soak sets it, because five copies of a 1M-row dataset are the likely problem; until then it is 2 GiB.
- A clean exit or an explicit save deletes the autosaves of that project.
- On start, autosaves that remain mean the last session did not end cleanly: `project_recovery` lists them (newest first, with their names and the file system's modification time) and the UI offers the newest. `project_recover { id }` opens one as an unsaved project; `project_discard_recovery` deletes them.

### 9. IPC protocol additions (ADR-0017 §5: additive)

| Command | Reply | Notes |
|---|---|---|
| `project_new` | `project` | An empty session |
| `project_open { path }` | `project` | Replaces the session; warnings in `ProjectSummary.diagnostics` |
| `project_save` | `project` | To the current path; `SNR-APP-030` if the project has none |
| `project_save_as { path, embedData }` | `project` | `embedData: false` links datasets that came from files |
| `project_recent` | `recent` | Up to 10 paths, kept in the app-config folder (a local file, never in a project) |
| `project_recovery` | `recovery` | Autosaves left by a crash |
| `project_recover { id }` | `project` | |
| `project_discard_recovery` | `recovery` | |

`ProjectSummary`: name, path (as the user chose it), whether it has unsaved changes, specs, datasets with their storage and status, and diagnostics.

### 10. Codes

`SNR-APP-030` no project path; `031` newer major version; `032` unsafe or damaged bundle; `033` absolute path refused; `034` linked data missing or changed (warning); `035` newer minor version or unknown members (warning). Amendment 1 (§12) adds unknown storages to `035`, a function that cannot be sampled to `034`, and retires `089`. Amendment 2 (§13) adds `093`: an embedded dataset fingerprinted again (warning); a function whose fingerprint changed on re-sampling is `093` too (§12).

### 11. Testing

- Round trip: a project with two specs, an embedded and a linked dataset and each reserved folder reopens with specs byte for byte and data equal by fingerprint; saving it again without changes gives identical bytes.
- A property test: random spec texts and small tables round-trip.
- Crash injection: an interrupted save leaves the previous file readable; a session dropped without a clean exit leaves autosaves that the next start offers, and recovering yields the last snapshot.
- Refusals: zip-slip names, an oversized member, a bad ratio, a tampered member, a missing listed member, a deflated Parquet member, a newer major version; one test per code.
- Linked data: a link to a non-data file, a device, a directory and a symbolic link to a disallowed target are refused unread; a fingerprint mismatch leaves the dataset unavailable and out of the next save.
- Memory: opening a project with a large stored Parquet member does not allocate the member's size before decoding (checked with a counting allocator around the reader, as A05-T10 does for the audio thread).
- No absolute path is ever written: a property test scans every byte of saved bundles for the temporary folder's absolute path and for drive or root prefixes in manifest paths.
- `cargo fuzz` target `project_open` in `nightly.yml`.

### 12. Amendment 1 (2026-11-01): format 1.1, function datasets and unknown storages

| Date | Change | Approved |
|---|---|---|
| 2026-11-01 | `formatVersion` 1.1: `storage: "function"`; unknown storages read as unavailable datasets and kept on re-save; 1.1 written only when needed | Coordinator, under the owner's delegation of contract approvals (C03-T08) |
| 2026-11-01 | Implemented in `sonarithm_app::project` (C03-T08): the tests of the list below, with the `future-kind` fixture crafted by hand; `SNR-APP-089` retired | — |

**Why.** C03-T08 opens a function as a dataset (ADR-0017 "Functions"): its table is sampled from an expression, so no file backs it. Format 1.0 can only link a file or embed a Parquet snapshot. Embedding the samples would save numbers that look like data and lose the function: the expression, the domain and the critical points CURVASONA finds from it (07 CURVASONA). A project reopened that way would no longer be a function, and its cues would come from whatever the analyzer could still read. So until this amendment is implemented, saving a project with a function dataset is refused with `SNR-APP-089` (C03-T08a), and the format gains a storage that holds the definition instead.

**A function storage.** A dataset entry may have `storage: "function"` with a `function` object and no `path` or `link`:

```json
{ "id": "d3", "name": "f(x) = x^3 - 3*x", "storage": "function",
  "function": { "expr": "x^3 - 3*x", "domain": [-3, 3], "samples": 1000 },
  "fingerprint": "sha256:…", "rows": 1003 }
```

| Field | Rule |
|---|---|
| `function.expr` | The canonical form (ADR-0028), so the saved text is stable whatever the user typed |
| `function.domain` | `[min, max]` |
| `function.samples` or `function.step` | As the function source has them; exactly one, the default (1000 samples) written out |
| `function.variables` | Named constants, keys sorted; omitted when empty |
| `fingerprint`, `rows` | Of the sampled table, as for other datasets |

No data member is written: the definition is the dataset. The manifest stays canonical JSON (§3), so the entry is byte-stable.

**Reading.** A 1.1 reader samples the function again with CURVASONA's limits (the expression language's budgets, ADR-0028) and compares the fingerprint. Sampling is deterministic (ADR-0013), so a mismatch means CURVASONA samples differently from the build that saved the project (a fix such as F-194 can add or merge rows). That is a warning (`SNR-APP-093`, naming the dataset by its name), not a refusal: the definition is what the project stores, so the function opens with the new samples, and the next save records the new fingerprint. This follows §13: `093` is the warning for a dataset that opens with a fingerprint another build computed differently, and `034` keeps meaning that linked data is unavailable. Until 2026-11-26 this case was `034`; no released build wrote it. An expression this build cannot read (`SNR-ENG-400` to `404`) leaves the dataset unavailable with that diagnostic, and its entry is kept on re-save (below).

**Unknown storages.** RFC-0002 §5 lets a 1.x reader open a newer minor version and ignore unknown manifest fields, but a storage value it does not know is not a field: read strictly, the entry fails to parse, and the whole bundle is refused as damaged (`SNR-APP-032`). From 1.1, a reader treats a dataset entry whose `storage` it does not know as an **unavailable dataset**: it warns with `SNR-APP-035`, naming the dataset and the storage; specs that use it report `SNR-COMP-026` when compiled, as for missing linked data (§4); and on re-save the entry is written back byte for byte (its known and unknown fields alike), so a newer build's data survives a round trip through an older one. A future storage then needs only a minor version.

**Writing.** A writer writes `formatVersion` 1.1 only when the project has a function dataset or keeps an unknown-storage entry, and 1.0 otherwise, so projects without functions stay byte-identical to what 1.0 writers produce. A 1.0 reader (only development builds; no released build reads projects) refuses a 1.1 bundle with a function dataset as damaged; that is the behaviour this amendment fixes for later versions.

**Codes.** `SNR-APP-089` (a project with a function dataset cannot be saved) is retired when this lands in code: it stays registered as retired and is never reused. `SNR-APP-093` (§13) and `035` gain the cases above; `034` gains only a function this build cannot sample.

**Testing** (in the implementation PR):

- A function dataset round-trips: definition, rows and fingerprint equal, and saving again without changes gives identical bytes.
- A fingerprint mismatch (a fixture whose fingerprint is altered) opens with `SNR-APP-093`, and the new fingerprint is saved.
- A fixture bundle with `storage: "future-kind"` opens with `SNR-APP-035`, the dataset unavailable; saving keeps its entry byte for byte.
- A project without functions is written as 1.0, byte-identical to before.
- The `project_open` fuzz target gains function and unknown-storage entries.

### 13. Amendment 2 (2026-11-26): fingerprints computed by another build

| Date | Change | Approved |
|---|---|---|
| 2026-11-26 | An embedded dataset whose member SHA-256 verifies but whose fingerprint differs opens with the warning `SNR-APP-093` and the fingerprint this build computes, which the next save records; a member SHA-256 mismatch still refuses (`SNR-APP-032`); linked data is unchanged (`SNR-APP-034`), since the format stores no hash of a linked file. No format version change | Coordinator, under the owner's delegation of contract approvals ([#476](https://github.com/DuhItzAniket/SONARITHM/issues/476)) |

**Why.** The data fingerprint is SHA-256 over Arrow IPC bytes (03 §2), so it depends on the Arrow version as well as on the data. Bumping arrow from 60.0 to 60.2 (#470) moved every fingerprint without changing any data (F-222). The B05-T04 reader compared an embedded dataset's fingerprint with the manifest's and refused the whole project as damaged on a mismatch, so every project with embedded data saved by an earlier build could no longer be opened (F-223). That check guards nothing the member hash does not already guard: §6 (3) verifies every listed member against its SHA-256 before anything is parsed, so the Parquet bytes are the ones the project saved.

**Embedded data.** After the member's SHA-256 verifies (§6), a reader decodes the dataset and computes its fingerprint.

- If it equals the manifest's, nothing changes.
- If it differs, the dataset **opens**, with the warning `SNR-APP-093` naming it by its file name only (§4). The dataset carries the fingerprint this build computes, so the next save records it, as for a re-sampled function dataset (§12). Opening and saving without other changes therefore changes the bundle's bytes once.
- A member whose SHA-256 does not match is real damage and still refuses the project (`SNR-APP-032`, §6).

**Linked data.** A linked entry records only `link`, `fingerprint` and `rows` (§3); the format stores no size or hash of the file's bytes. A reader therefore cannot tell a file that changed from a fingerprint that another build computed, so a mismatch stays `SNR-APP-034` and the dataset stays unavailable until the user opens the file again (§4). Recording a linked file's size and SHA-256, so that a later fingerprint change can be told apart, needs a manifest field and a minor version; it belongs with the fingerprint scheme change proposed in #469.

**Version.** The manifest does not change, so writers keep writing 1.0 (or 1.1, §12). A 1.0 reader that predates this amendment (development builds only; no released build reads or writes projects) still refuses such a project; this amendment fixes that for later builds.

**Codes.** `SNR-APP-093` (warning): an embedded dataset was fingerprinted again. `SNR-APP-034` keeps its meaning.

**Testing** (in the same PR):

- A fixture saved by a build from before #470, with an embedded and a linked dataset, opens: the embedded dataset with `SNR-APP-093`, available and compilable; the linked one with `SNR-APP-034`, unavailable. Saving records the new fingerprint for the embedded dataset and keeps the linked entry; reopening gives no `SNR-APP-093`.
- The same fixture with one byte of its Parquet member changed is refused with `SNR-APP-032`.

### 14. Amendment 3 (2026-11-26): format 1.2, fingerprint schemes and linked-file hashes

| Date | Change | Approved |
|---|---|---|
| 2026-11-26 | `formatVersion` 1.2 ([RFC-0008 §6](0008-value-based-data-fingerprint.md)): every dataset entry has `fingerprintScheme`; a linked entry also has the file's `bytes` and `sha256`. Every writer writes 1.2 | Coordinator, under the owner's delegation of contract approvals (RFC-0008 accepted 2026-11-26) |

- **Why.** The value-based fingerprint (scheme 2) replaces the Arrow IPC one, so every entry says which scheme computed its `fingerprint`. A linked entry records the file's size and SHA-256, so a later build can tell a changed file from a new fingerprint scheme, which §13 could not do for linked data.
- **Writing.** Every project is written as 1.2, because every entry now has `fingerprintScheme`. This ends §12's "1.0 when nothing of 1.1 is used": a project saved by this build is not byte-identical to one saved before it.
- **Reading** (RFC-0008 §6):
  - an entry without `fingerprintScheme` is scheme 1;
  - **embedded or function, any scheme:** as §12 and §13 (a fingerprint that differs after a verified member hash is `SNR-APP-093`);
  - **linked, scheme 1:** unavailable (`SNR-APP-034`) with a pointer to **Check and relink this file**, never opened on its row count alone;
  - **linked, scheme 2:** the file's size and SHA-256 must match, then its fingerprint; a fingerprint of another scheme with a matching hash is `SNR-APP-093`. A mismatch is `SNR-APP-034` with the same pointer.
- **Relinking** is two protocol commands, `dataset_relink_check` and `dataset_relink` (ADR-0017 "Relinking linked data").
- **Older readers.** A 1.0 or 1.1 reader opens a 1.2 project with `SNR-APP-035` and ignores the new fields (§5). Its next save drops them and writes its own version.
- **Tests.** `crates/sonarithm-app/tests/projects.rs`: `rfc_0008_a_link_from_an_older_build_is_checked_relinked_and_saved` and `rfc_0008_a_same_length_file_with_other_values_is_never_opened_silently`, on the pre-#470 fixture.

### 15. Amendment 4 (2026-12-26): each dataset keeps its storage, and earlier sessions' autosaves are kept

| Date | Change | Approved |
|---|---|---|
| 2026-12-26 | Behaviour only; `formatVersion` stays 1.2. Save keeps how each dataset is stored; no data is copied or linked without a choice; autosaves of an earlier session are kept until the user answers; a timer writes the last changes. Replaces §8's second, third and fourth points, and §9's note on `project_save` | Coordinator, under the owner's delegation of contract approvals (B05-T09) |
| 2026-12-26 | Behaviour only; `formatVersion` stays 1.2. A new dataset's ID is above every ID the project names; closing a dataset takes its corrections out of the project and the dataset out of the session's autosaves ("Closing a dataset" below) | Coordinator, under the owner's delegation (B05-T09; F-302, F-303) |
| 2026-12-26 | Behaviour only; `formatVersion` stays 1.2. The name of a project follows its file on Save as, unless it is the project's own ("Name" below). Written down: Save as does not copy SoundFonts | Coordinator, under the owner's delegation (B05-T09) |

**Storage.** §9 let `project_save` link whatever came from a file, so a project saved with its data lost it at the next Save. Now:

- The app remembers how each dataset is stored: as the project had it when opened, or as the last save wrote it. **Save keeps each one as it is.** A project may hold both kinds, since `storage` has always been per dataset; only the writer treated it as one choice.
- **The choice for new data** is the project's: none yet, embed, or link. Save as sets it when the project has data, and so does the first Save that has to ask. A project just opened has the choice its data shows: embed when all of it is embedded, link when all of it is linked, and none when it has no data or both kinds. Function datasets (§12) and entries of an unknown storage say nothing about it.
- **With no choice, data is never copied or linked silently:** the save is refused with `SNR-APP-101` until the user has chosen.
- Save as applies its choice to every dataset. Data that came from no file cannot be linked and is embedded, and the dialog says so. A recovered project has no choice yet: its autosave embedded everything, but the user did not decide that.
- **A link of unavailable data follows the project.** Saved to another folder, an autosave included, the link is written again from the new folder to the same file, which need not exist. Where no relative path leads there (another drive), the entry is written without `link`, never with one that points elsewhere, and the save warns with `SNR-APP-034`, naming the file. A reader has always treated a linked entry without `link` as unavailable. Relinking follows the link from the folder it was read in, so it works after such a save, and after a recovery.

**Name.** A name that is "Untitled", or that equals the name of the project's old file without its extension, came from no one's choice, so on Save as it becomes the new file's name without its extension. Any other name, such as one another program wrote, is the project's own and is kept. Before, only an untitled project took a name, so a copy carried the old file's name, which was shown, spoken and shared with it. The desktop app shows and says the open file's name.

**Known limit: SoundFonts.** A spec may name a SoundFont by a path relative to the project's folder. Save as neither copies that file nor rewrites the path, so in another folder the SoundFont is not found, its tracks play the mallet and the compile reports `SNR-APP-100`. The desktop app compiles after Save as, so this is said at once. The user can copy the SoundFont beside the new project.

**Autosaves.** §8 kept one rotation for all sessions, and a save or a clean exit emptied it, so someone who had not yet answered the recovery offer lost the recovered work without being told.

- Each running session writes to its own folder, `autosave/session-<k>/`, and holds a lock on the file `session.lock` in it. The operating system releases the lock when the process ends, however it ends. **A locked folder belongs to a running copy of the app** and is never offered, pruned or deleted by another; an unlocked one was left by a session that did not end cleanly. Where the file system cannot lock, the folder is neither offered nor deleted.
- The limits of §8 (5 autosaves, 2 GiB) apply to the running session's folder. A save, a clean exit, and New, Open or Recover empty that folder only.
- Of an earlier session only the newest autosave is kept. It stays until the user recovers or discards it. Autosaves written before this amendment lie in `autosave/` itself and count as one earlier session.
- `project_recovery` lists one autosave for each earlier session, newest first. After `project_recover` the earlier autosave is deleted only once the running session has written its own copy.
- **Timer.** A change is autosaved at once when the last autosave is 30 s old or older, and otherwise when it becomes so, whether or not another change follows. A thread of the app core writes it, not the thread that runs commands and never the audio thread. Nothing is written when nothing has changed. An autosave that cannot be written is tried again after 30 s.
- A crash can still lose the changes of the last 30 s.
- A session without a spec has no autosave, since a project needs one.

**Closing a dataset.** The desktop app can close any dataset, so IDs can have gaps, and closed data must be gone.

- A new dataset gets the ID `d<n>` with `n` above every number in use: those of the project's datasets, unavailable and unknown ones included, of the datasets its specs read, open or not, and of its corrections. Before, `n` was the number of datasets plus one, so after a close and a reopen a new file could take the ID of another and replace its data ([F-302](../research-paper/findings-log.md)). Numbers of 2^31 and more in a file are not counted.
- The dataset's member `annotations/corrections-<id>.json` leaves the project with it ([F-303](../research-paper/findings-log.md)).
- An autosave without the dataset is written at once, not after the 30 s, and then the session's older autosaves are deleted. If it cannot be written, they stay until a later one is. When nothing is unsaved, or there is no spec, all of the session's autosaves are deleted.

**Tests** (`crates/sonarithm-app/tests/project_ui.rs`): Save after "include the data" still embeds; a mixed project keeps each dataset as it was; a project without data asks once before it copies any; an unanswered recovery offer survives a save and a clean exit; a second copy of the app is not offered the first one's autosaves; the timer writes the last change and nothing more; `overwrite: false` never replaces a file; the link of unavailable data still leads to its file after Save as to another folder, and a link that cannot be written is named.

## Drawbacks

- ZIP is more complex than a folder; the reader must defend against crafted archives.
- Embedded snapshots make projects large; linking trades size for portability.
- Dropping timestamps loses information some users might expect in the file.

## Rationale and alternatives

- **A folder instead of a ZIP:** easy to diff, but not one file to share or attach; 12 §4 already chose ZIP.
- **SQLite:** one file and incremental writes, but a large dependency, non-deterministic page layout, and harder to inspect without tools.
- **Arrow IPC instead of Parquet for data:** faster to load, larger on disk; Parquet is A04's archival format and keeps `snr.*` metadata (A04-T03).
- **Timestamps in the manifest:** rejected above for determinism and privacy; the recent list and recovery use the file system's times.

## Prior art

- OpenDocument and OOXML: ZIP containers with a manifest; ODF's `mimetype` first member inspired "manifest first".
- Reproducible builds (`SOURCE_DATE_EPOCH`, fixed ZIP timestamps in `jar` and `zip -X`): fixed entry times for byte-stable archives.
- Python wheels' `RECORD` file: per-member SHA-256 and sizes, checked on install.

## Accessibility impact

Opening, saving and recovery are announced through the app core's events and replies, which carry text for every outcome: warnings name the dataset and say what still works (A11Y-17, A11Y-24). Recovery is a single, dismissible prompt, not a modal that traps focus (09 §7). The format stores no presentation-only information, so nothing visual is lost for screen-reader users. The manual check is part of B05-T07 and B07's matrix.

## Research impact

None on design rules or defaults: the project stores specs, and specs carry every perceptual choice. Byte-identical bundles strengthen ADR-0013's reproducibility claim (H-08): a project's SHA-256 can be cited next to a render manifest.

## Unresolved questions

All three were resolved at acceptance (2026-10-21):

1. `created` and `modified` are dropped from the manifest (§3); 12 §4 is updated.
2. At most 5 autosaves, at most every 30 s, within a total size budget set from B05-T07 (§8; the budget is TODO(verify)).
3. A broken link shows the dataset's file name only, never directories (§4).

The size budget's value is the only open number; B05-T07 measures it.

## Future possibilities

- Signed projects (a detached signature member) for shared research artifacts.
- Embedding rendered audio for archival, behind an explicit option.
- A `sonarithm project` CLI command to inspect, verify and extract bundles.
