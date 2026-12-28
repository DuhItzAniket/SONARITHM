// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The profile commands of the app core (ADR-0020; B03-T08).

use std::path::{Path, PathBuf};

use sonarithm::{Mark, Spec};
use sonarithm_audaxis::announce::{Part, Settings as ComposerSettings};

use super::App;
use super::modalities::Silencer;
use crate::codes;
use crate::ipc::{IpcError, KeySource, ProfileInfo, Reply};
use crate::profile::{
    self, EffectiveSetting, Layer, Layers, MarkPreference, PRESET_PREFIX, PROJECT_ID, PartName,
    Profile,
};

/// The project profile's member in a `.sonarithm` bundle (RFC-0002 §2, ADR-0020 §2).
pub(super) const PROJECT_MEMBER: &str = "profiles/project-profile.json";
/// User profiles live here, under the app-config folder.
const PROFILES_DIR: &str = "profiles";

fn unknown(id: &str) -> IpcError {
    IpcError::new(
        &codes::UNKNOWN_PROFILE,
        format!("No profile has the ID {id}, or it cannot be changed."),
    )
}

fn user_id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id != PROJECT_ID
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A file the user chose to import: a regular `.json` file (ADR-0017 §7).
fn import_file(path: &str) -> Result<PathBuf, IpcError> {
    let path = Path::new(path);
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let refuse = |why: &str| IpcError::new(&codes::FILE_REFUSED, format!("`{name}` {why}"));
    if !name.to_ascii_lowercase().ends_with(".json") {
        return Err(refuse("is not a profile file (.json)."));
    }
    let canonical = path
        .canonicalize()
        .map_err(|_| refuse("cannot be found."))?;
    if !canonical.is_file() {
        return Err(refuse("is not a file."));
    }
    Ok(canonical)
}

/// A file to export to: an absolute `.json` path in an existing folder.
fn export_file(path: &str) -> Result<PathBuf, IpcError> {
    let path = Path::new(path);
    let name = path.file_name().filter(|_| path.is_absolute());
    let folder = path.parent().and_then(|f| f.canonicalize().ok());
    let refuse = || {
        IpcError::new(
            &codes::EXPORT_PATH,
            "Export a profile to a .json file in an existing folder.",
        )
    };
    let (Some(name), Some(folder)) = (name, folder) else {
        return Err(refuse());
    };
    if !name
        .to_string_lossy()
        .to_ascii_lowercase()
        .ends_with(".json")
    {
        return Err(refuse());
    }
    let target = folder.join(name);
    if target.is_dir() {
        return Err(refuse());
    }
    Ok(target)
}

fn part(name: PartName) -> Part {
    match name {
        PartName::Series => Part::Series,
        PartName::X => Part::X,
        PartName::Value => Part::Value,
        PartName::Position => Part::Position,
        PartName::Level => Part::Level,
        PartName::Tags => Part::Tags,
        PartName::Provenance => Part::Provenance,
        PartName::Hint => Part::Hint,
    }
}

impl App {
    fn profiles_dir(&self) -> PathBuf {
        self.config_dir.join(PROFILES_DIR)
    }

    /// The user's profiles that read cleanly, by ID.
    fn user_profiles(&self) -> Vec<(String, Profile)> {
        let Ok(entries) = std::fs::read_dir(self.profiles_dir()) else {
            return Vec::new();
        };
        let mut found: Vec<(String, Profile)> = entries
            .filter_map(Result::ok)
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                let id = name.strip_suffix(".json")?.to_owned();
                if !user_id_ok(&id) {
                    return None;
                }
                let bytes = std::fs::read(entry.path()).ok()?;
                let (profile, _) = profile::parse(&bytes).ok()?;
                Some((id, profile))
            })
            .collect();
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found
    }

    /// The profile with `id`: a preset, a user profile, or the project's.
    pub(super) fn find_profile(&self, id: &str) -> Option<Profile> {
        if id == PROJECT_ID {
            return self.project_profile();
        }
        if id.starts_with(PRESET_PREFIX) {
            return profile::presets()
                .into_iter()
                .find(|(preset, _)| preset == id)
                .map(|(_, p)| p);
        }
        if !user_id_ok(id) {
            return None;
        }
        let bytes = std::fs::read(self.profiles_dir().join(format!("{id}.json"))).ok()?;
        profile::parse(&bytes).ok().map(|(p, _)| p)
    }

    /// The active profile, if one is set and readable.
    pub(super) fn active_profile(&self) -> Option<Profile> {
        self.settings
            .active_profile
            .as_deref()
            .and_then(|id| self.find_profile(id))
    }

    /// The project's profile, if the project carries a valid one.
    pub(super) fn project_profile(&self) -> Option<Profile> {
        let bytes = self.project.reserved.get(PROJECT_MEMBER)?;
        profile::parse(bytes).ok().map(|(p, _)| p)
    }

    /// The effective interaction preferences (12 §3).
    pub(super) fn interaction(&self) -> profile::Interaction {
        let active = self.active_profile();
        let project = self.project_profile();
        profile::effective(&Layers {
            settings: &self.settings,
            profile: active.as_ref(),
            project: project.as_ref(),
            session: &self.session_prefs,
        })
    }

    /// The composer settings of the effective verbosity and part order (A11Y-12).
    pub(super) fn composer_settings(&self) -> ComposerSettings {
        let interaction = self.interaction();
        let mut settings = ComposerSettings::default();
        settings.verbosity = match interaction.verbosity {
            crate::settings::Verbosity::Verbose => sonarithm_audaxis::announce::Verbosity::Verbose,
            _ => sonarithm_audaxis::announce::Verbosity::Terse,
        };
        if let Some(order) = interaction.part_order {
            settings.terse = order.terse.into_iter().map(part).collect();
            settings.verbose = order.verbose.into_iter().map(part).collect();
        }
        settings
    }

    /// The spec to compile: `text` with the profile and project layers filled in.
    pub(super) fn effective_spec(
        &self,
        text: &str,
    ) -> Result<(String, Vec<EffectiveSetting>), IpcError> {
        let active = self.active_profile();
        let project = self.project_profile();
        let layers = profile::sound(active.as_ref(), project.as_ref());
        profile::effective_spec(text, &layers, &self.data_by_id())
    }

    /// The open data by the dataset's ID.
    pub(super) fn data_by_id(&self) -> std::collections::BTreeMap<String, sonarithm::DataBundle> {
        self.datasets
            .values()
            .map(|open| (open.summary.id.clone(), open.bundle.clone()))
            .collect()
    }

    /// The directions the profile layers decide, for what reads the spec as written.
    pub(super) fn polarity_profile(&self) -> sonarithm::PolarityProfile {
        let active = self.active_profile();
        let project = self.project_profile();
        profile::polarity_profile(&profile::sound(active.as_ref(), project.as_ref()))
    }

    /// The marks the profile layers prefer, if any.
    pub(super) fn preferred_marks(&self) -> Option<MarkPreference> {
        let active = self.active_profile();
        let project = self.project_profile();
        profile::sound(active.as_ref(), project.as_ref())
            .into_iter()
            .filter_map(|(_, sound)| sound.marks)
            .next_back()
    }

    pub(super) fn profile_list(&self, warnings: &[IpcError]) -> Reply {
        let active = self.settings.active_profile.as_deref();
        let mut profiles: Vec<ProfileInfo> = profile::presets()
            .into_iter()
            .chain(self.user_profiles())
            .map(|(id, p)| ProfileInfo {
                active: Some(id.as_str()) == active,
                preset: id.starts_with(PRESET_PREFIX),
                id,
                name: p.name,
            })
            .collect();
        if let Some(project) = self.project_profile() {
            profiles.push(ProfileInfo {
                id: PROJECT_ID.to_owned(),
                name: project.name,
                preset: false,
                active: false,
            });
        }
        Reply::Profiles {
            profiles,
            warnings: warnings.iter().map(super::projects::warning_info).collect(),
        }
    }

    pub(super) fn profile_get(&self, id: &str) -> Result<Reply, IpcError> {
        let profile = self.find_profile(id).ok_or_else(|| unknown(id))?;
        Ok(Reply::Profile {
            id: id.to_owned(),
            profile,
        })
    }

    pub(super) fn profile_activate(&mut self, id: Option<String>) -> Result<Reply, IpcError> {
        if let Some(id) = &id
            && (id == PROJECT_ID || self.find_profile(id).is_none())
        {
            return Err(unknown(id));
        }
        let next = id.as_deref().and_then(|id| self.find_profile(id));
        let mut settings = self.settings.clone();
        settings.active_profile = id;
        self.refuse_silence(
            Silencer::Profile,
            &settings,
            next.as_ref(),
            self.project_profile().as_ref(),
        )?;
        self.change_settings(settings)?;
        self.say_kept_speech();
        self.transport.configure(self.output_config())?;
        self.notice_reserved_profile_keys();
        Ok(self.profile_list(&[]))
    }

    /// Says once, as a settings notice, that the active profile's file binds commands to
    /// reserved combinations, which the effective keymap leaves out (keyboard §13 rule 6;
    /// a file edited by hand, since saving and importing refuse it). It names the commands,
    /// not the chords the file holds. Sent when the profile becomes active: at start-up and
    /// on `profile_activate`.
    pub(super) fn notice_reserved_profile_keys(&mut self) {
        let Some(profile) = self.active_profile() else {
            return;
        };
        let commands = crate::keymap::reserved_commands(&profile.interaction.keymap);
        if !commands.is_empty() {
            self.notice(crate::settings::keys_notice(KeySource::Profile, commands));
        }
    }

    /// A new user ID for `name`: its slug, made unique.
    fn new_id(&self, name: &str) -> String {
        let mut slug: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        slug = slug
            .split('-')
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("-");
        slug.truncate(48);
        if slug.is_empty() || slug == PROJECT_ID {
            "profile".clone_into(&mut slug);
        }
        // Any file counts, also one that cannot be read: a damaged profile, or one of a newer
        // version, must not be replaced by an import, least of all the profile in use.
        // The ID in use counts even when its file is gone: a new profile must not come into use
        // by its name alone, past the check of its outputs.
        let taken = |id: &str| {
            self.settings.active_profile.as_deref() == Some(id)
                || self
                    .profiles_dir()
                    .join(format!("{id}.json"))
                    .try_exists()
                    .unwrap_or(true)
        };
        let mut id = slug.clone();
        let mut n = 2;
        while taken(&id) {
            id = format!("{slug}-{n}");
            n += 1;
        }
        id
    }

    /// Writes a user profile, crash-safely.
    fn write_user(&self, id: &str, profile: &Profile) -> Result<(), IpcError> {
        let bytes = profile::write(profile)?;
        let dir = self.profiles_dir();
        std::fs::create_dir_all(&dir).map_err(|err| {
            IpcError::new(
                &codes::SETTINGS_WRITE,
                format!("The profiles folder could not be created: {}.", err.kind()),
            )
        })?;
        crate::settings::write_atomically(&dir.join(format!("{id}.json")), &bytes, None).map_err(
            |detail| {
                IpcError::new(
                    &codes::SETTINGS_WRITE,
                    format!("The profile could not be saved: {detail}."),
                )
            },
        )
    }

    pub(super) fn profile_save(
        &mut self,
        id: Option<&str>,
        profile: &Profile,
    ) -> Result<Reply, IpcError> {
        profile::validate(profile)?;
        profile::check_keys(profile)?;
        let active = self.active_profile();
        let project = self.project_profile();
        if id == Some(PROJECT_ID) {
            self.refuse_silence(
                Silencer::Profile,
                &self.settings,
                active.as_ref(),
                Some(profile),
            )?;
        } else if id.is_some() && id == self.settings.active_profile.as_deref() {
            self.refuse_silence(
                Silencer::Profile,
                &self.settings,
                Some(profile),
                project.as_ref(),
            )?;
        }
        match id {
            Some(PROJECT_ID) => {
                let bytes = profile::write(profile)?;
                self.project
                    .reserved
                    .insert(PROJECT_MEMBER.to_owned(), bytes);
                self.changed();
            }
            Some(id) if id.starts_with(PRESET_PREFIX) || !user_id_ok(id) => {
                return Err(unknown(id));
            }
            Some(id) => self.write_user(id, profile)?,
            None => {
                let id = self.new_id(&profile.name);
                self.write_user(&id, profile)?;
            }
        }
        self.say_kept_speech();
        self.transport.configure(self.output_config())?;
        Ok(self.profile_list(&[]))
    }

    pub(super) fn profile_import(&mut self, path: &str) -> Result<Reply, IpcError> {
        let file = import_file(path)?;
        let size = std::fs::metadata(&file).map_or(0, |m| m.len());
        if size > profile::MAX_BYTES as u64 {
            return Err(IpcError::new(
                &codes::PROFILE_INVALID,
                "The profile is not valid: it is larger than 1 MiB.",
            ));
        }
        let bytes = std::fs::read(&file).map_err(|err| {
            IpcError::new(
                &codes::FILE_REFUSED,
                format!("The profile could not be read: {}.", err.kind()),
            )
        })?;
        let (imported, warnings) = profile::parse(&bytes)?;
        profile::check_keys(&imported)?;
        let id = self.new_id(&imported.name);
        self.write_user(&id, &imported)?;
        Ok(self.profile_list(&warnings))
    }

    pub(super) fn profile_export(&self, id: &str, path: &str) -> Result<Reply, IpcError> {
        let profile = self.find_profile(id).ok_or_else(|| unknown(id))?;
        let target = export_file(path)?;
        let bytes = profile::write(&profile)?;
        crate::settings::write_atomically(&target, &bytes, None).map_err(|detail| {
            IpcError::new(
                &codes::EXPORT_FAILED,
                format!("The profile could not be exported: {detail}."),
            )
        })?;
        Ok(self.profile_list(&[]))
    }

    /// The one-key flip (SDR-15): toggles `field` in the active user profile (a copy of a
    /// preset, or a new profile, when needed), saves it, and recompiles.
    pub(super) fn profile_flip_polarity(&mut self, field: &str) -> Result<Reply, IpcError> {
        if self.spec.is_none() {
            return Err(IpcError::new(
                &codes::NO_SPEC,
                "There is no spec whose polarity to flip.",
            ));
        }
        let active = self.settings.active_profile.clone();
        let (id, mut profile) = match active {
            Some(id) if user_id_ok(&id) => {
                let profile = self.find_profile(&id).ok_or_else(|| unknown(&id))?;
                (id, profile)
            }
            Some(id) => {
                let mut copy = self.find_profile(&id).ok_or_else(|| unknown(&id))?;
                copy.name = format!("{} (mine)", copy.name);
                (self.new_id(&copy.name), copy)
            }
            None => {
                let profile = Profile::new("My profile");
                (self.new_id(&profile.name), profile)
            }
        };
        let polarity = profile.sound.polarity.get_or_insert_with(Default::default);
        if !polarity.flipped_fields.remove(field) {
            polarity.flipped_fields.insert(field.to_owned());
        }
        self.write_user(&id, &profile)?;
        if self.settings.active_profile.as_deref() != Some(id.as_str()) {
            let mut settings = self.settings.clone();
            settings.active_profile = Some(id);
            self.change_settings(settings)?;
        }
        self.compile()
    }

    pub(super) fn settings_effective(&self) -> Result<Reply, IpcError> {
        let mut settings = self.interaction().view;
        if let Some(text) = self.spec.as_deref() {
            let (_, sound) = self.effective_spec(text)?;
            settings.extend(sound);
        }
        settings.retain(|s| s.layer != Layer::Default || !s.value.is_null());
        Ok(Reply::Effective { settings })
    }

    /// A quick spec over an open dataset with the preferred marks (SDR-38), set as an
    /// undoable edit. It is always an analysis spec; the caller runs it as an edit, which
    /// says the mode it replaced (SDR-36).
    pub(super) fn spec_quick(
        &mut self,
        dataset: &str,
        x: Option<String>,
        y: &str,
    ) -> Result<Reply, IpcError> {
        let open = self
            .datasets
            .values()
            .find(|open| open.summary.id == dataset)
            .ok_or_else(|| super::unknown_dataset(dataset))?;
        // A function plays as the facade's own function spec has it: one glide of
        // `FUNCTION_DURATION_S` along x, with its critical points as earcons (04 §6.3, 07
        // CURVASONA). Its 1,000 samples as tones, at the pace of data, would last over five
        // minutes. The glide stays whatever marks the profile prefers: that many tones in
        // eight seconds would blur (SDR-19).
        if let Some(source) = &open.function
            && x.as_deref().is_none_or(|x| x == "x")
        {
            let spec = sonarithm::function_spec(source, sonarithm::FUNCTION_DURATION_S);
            let value = quick_value(&spec, dataset, &open.summary.name)?;
            return self.set_quick(value, y);
        }
        // The dataset's own name, such as the file's (never its folder), is what the explorer
        // calls the whole dataset.
        let mut quick = self
            .snr
            .quick()
            .data(open.bundle.clone())
            .name(&open.summary.name)
            .y(y);
        if let Some(x) = x {
            quick = quick.x(x);
        }
        match self.preferred_marks() {
            Some(MarkPreference::Discrete) => quick = quick.mark(Mark::Tone),
            Some(MarkPreference::Continuous) => quick = quick.mark(Mark::Glide),
            None => {}
        }
        let spec = quick.spec().map_err(|err| super::first_error(&err))?;
        let mut value = quick_value(&spec, dataset, &open.summary.name)?;
        // The template states the overview rate, 3 points per second (SDR-19). That is what a
        // spec without a rate gets too, so it is left open here: a rate in the spec would win
        // over the listener's own (ADR-0020 §3, SDR-38).
        if let Some(time) = value
            .pointer_mut("/substrate/time")
            .and_then(serde_json::Value::as_object_mut)
        {
            time.remove("pace");
        }
        // A function's critical points are its insights and earcons (C03-T08c, A11Y-28): the
        // facade's own function-spec block, so the explorer's N and Shift+N reach them. Other
        // datasets' quick specs are unchanged.
        if open.function.is_some() {
            value["analysis"] = sonarithm::function_analysis();
        }
        self.set_quick(value, y)
    }

    /// Sets a quick spec whose first track plays `y`.
    fn set_quick(&mut self, mut value: serde_json::Value, y: &str) -> Result<Reply, IpcError> {
        value["tracks"][0]["id"] = serde_json::json!(sonarithm_spec::track_id(y));
        value["tracks"][0]["channels"]["pitch"]["field"] = serde_json::json!(y);
        let text = serde_json::to_string_pretty(&value).unwrap_or_default();
        self.spec_set(text)
    }
}

/// `spec` as JSON, reading the open `dataset` and named `name`.
fn quick_value(spec: &Spec, dataset: &str, name: &str) -> Result<serde_json::Value, IpcError> {
    let mut value: serde_json::Value = serde_json::from_str(spec.text()).map_err(|err| {
        IpcError::new(
            &codes::BAD_REQUEST,
            format!("The quick spec is not JSON: {err}."),
        )
    })?;
    value["data"]["source"] = serde_json::json!({ "kind": "dataset", "id": dataset });
    value["name"] = serde_json::json!(name);
    Ok(value)
}
