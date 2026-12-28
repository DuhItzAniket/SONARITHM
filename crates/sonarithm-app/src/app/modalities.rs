// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The explorer's modality and verbosity toggles (B03-T09; keyboard-and-navigation §5.5;
//! A11Y-10, A11Y-12).
//!
//! A toggle flips the *effective* value, the one every output acts on, by writing the
//! explicit-UI-action layer (12 §3, ADR-0020 §3) on top of the profile. That layer is saved
//! in the settings, so the choice survives a restart and no profile overrides it later;
//! `choices_reset` returns to the profile's values. The outputs follow at once: speech off
//! logs announcements without speaking them, sonification off silences the master (cues
//! too), braille off empties the braille line, visual off hides the highlight (the UI reads
//! the effective view), and the verbosity is the composer's.
//!
//! Each change is announced with `E-MODE`, before speech goes off and after it comes back,
//! so it is always heard. Speech, sonification and braille are never all off at once: a
//! blind listener must not silence the app by accident (`SNR-APP-094`; INFER, OD-30).

use sonarithm_audaxis::announce::Announcement;
use sonarithm_audaxis::earcons::EarconId;
use sonarithm_i18n::Args;

use super::App;
use crate::codes;
use crate::ipc::{IpcError, Reply, SettingsNotice, SettingsNoticeInfo, ToggleTarget};
use crate::profile::{self, Layers, Profile};
use crate::settings::{Settings, UiChoices, Verbosity};

/// What would leave speech, sonification and braille all off, so that the refusal can name
/// the way out ([`App::refuse_silence`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Silencer {
    /// A profile chosen, or the one in use saved.
    Profile,
    /// The toggles reset to the profile's values.
    Reset,
    /// The settings saved.
    Settings,
}

impl App {
    /// Whether these layers, under the choices in `settings`, turn speech, sonification and
    /// braille all off.
    fn silent(settings: &Settings, active: Option<&Profile>, project: Option<&Profile>) -> bool {
        profile::effective(&Layers {
            settings,
            profile: active,
            project,
            session: &profile::choices_layer(&settings.choices),
        })
        .speech_kept
    }

    /// Refuses a change of the settings or of a profile that would turn the last of speech,
    /// sonification and braille off, and says so (`SNR-APP-094`; INFER, OD-30). Layers that
    /// already ask for that, such as an open project's, do not make every change refused:
    /// speech stays on against them ([`App::say_kept_speech`]).
    ///
    /// # Errors
    ///
    /// `SNR-APP-094`; the caller changes nothing.
    pub(super) fn refuse_silence(
        &self,
        by: Silencer,
        settings: &Settings,
        active: Option<&Profile>,
        project: Option<&Profile>,
    ) -> Result<(), IpcError> {
        let now = self.interaction();
        if now.speech_kept || !Self::silent(settings, active, project) {
            return Ok(());
        }
        let way = match by {
            // The sound is off by the listener's own choice, and S turns it on.
            Silencer::Profile if !now.modalities[0] => "sound",
            Silencer::Profile => "profile",
            Silencer::Reset => "reset",
            Silencer::Settings => "settings",
        };
        let text = self
            .toggle_text("announce-outputs-refused", &Args::new().text("way", way))
            .unwrap_or_else(|| {
                "Speech, sound and braille cannot all be off. Nothing was changed.".to_owned()
            });
        // Spoken as an error, so it is heard whatever is muted.
        self.transport
            .announce(Announcement::error(text.clone(), text.clone()));
        Err(IpcError::new(&codes::MODALITY_LOCKOUT, text))
    }

    /// Says once, as a settings notice, that speech stays on although a project, a file or
    /// the saved choices turn every output off. Called at start-up and wherever the layers
    /// change; it speaks again only after another output was on in between.
    pub(super) fn say_kept_speech(&mut self) {
        let kept = self.interaction().speech_kept;
        if kept && !self.told_kept_speech {
            let by_project = !Self::silent(&self.settings, self.active_profile().as_ref(), None);
            let what = if by_project {
                "This project turns"
            } else {
                "Your settings turn"
            };
            self.notice(SettingsNoticeInfo {
                error: IpcError::new(
                    &codes::MODALITY_LOCKOUT,
                    format!("{what} speech, sound and braille all off, so speech stays on."),
                ),
                notice: SettingsNotice::SpeechKept {
                    project: by_project,
                },
            });
        }
        self.told_kept_speech = kept;
    }

    /// `modality_toggle`: flips one effective modality, or the verbosity.
    ///
    /// # Errors
    ///
    /// `SNR-APP-094` when the change would leave no non-visual output. A choice that cannot
    /// be saved applies for the session.
    pub(super) fn modality_toggle(&mut self, target: ToggleTarget) -> Result<Reply, IpcError> {
        let current = self.interaction();
        let [sonification, speech, braille, visual] = current.modalities;
        let mut choices = self.settings.choices;
        let (key, on) = match target {
            ToggleTarget::Speech => {
                choices.speech = Some(!speech);
                ("speech", !speech)
            }
            ToggleTarget::Sonification => {
                choices.sonification = Some(!sonification);
                ("sonification", !sonification)
            }
            ToggleTarget::Braille => {
                choices.braille = Some(!braille);
                ("braille", !braille)
            }
            ToggleTarget::Visual => {
                choices.visual = Some(!visual);
                ("visual", !visual)
            }
            ToggleTarget::Verbosity => {
                let next = if current.verbosity == Verbosity::Verbose {
                    Verbosity::Terse
                } else {
                    Verbosity::Verbose
                };
                choices.verbosity = Some(next);
                ("verbosity", next == Verbosity::Verbose)
            }
        };
        // Speech that is on only because all else was off stays on when another output comes
        // back: it goes off when the listener says so, not as a side effect.
        let another = matches!(target, ToggleTarget::Sonification | ToggleTarget::Braille);
        if current.speech_kept && another {
            choices.speech.get_or_insert(true);
        }
        // No lockout: at least one of speech, sonification and braille stays on.
        let after = |chosen: Option<bool>, now: bool| chosen.unwrap_or(now);
        let audible = after(choices.speech, speech)
            || after(choices.sonification, sonification)
            || after(choices.braille, braille);
        if !audible {
            // Spoken as an error, so it is heard whatever is muted.
            if let Some(text) = self.toggle_text("announce-modality-lockout", &Args::new()) {
                self.transport
                    .announce(Announcement::error(text.clone(), text));
            }
            return Err(IpcError::new(
                &codes::MODALITY_LOCKOUT,
                "Speech, sonification and braille cannot all be off. Nothing was changed.",
            ));
        }
        let said = if target == ToggleTarget::Verbosity {
            self.toggle_text(
                "announce-verbosity-changed",
                &Args::new().text("verbosity", if on { "verbose" } else { "terse" }),
            )
        } else {
            self.toggle_text(
                "announce-modality-changed",
                &Args::new()
                    .text("modality", key)
                    .text("on", if on { "yes" } else { "no" }),
            )
        };
        // Speech going off: say so while it is still on. Everything else: apply, then say.
        let speech_off = target == ToggleTarget::Speech && !on;
        if speech_off {
            self.announce_mode(said.as_deref());
        }
        self.apply_choices(choices)?;
        if !speech_off {
            self.announce_mode(said.as_deref());
        }
        self.settings_effective()
    }

    /// `choices_reset`: clears the toggles' choices, back to the profile's values.
    ///
    /// # Errors
    ///
    /// `SNR-APP-094` when the lower layers would leave no non-visual output; the transport's
    /// errors, when its outputs cannot be configured.
    pub(super) fn choices_reset(&mut self) -> Result<Reply, IpcError> {
        let mut without = self.settings.clone();
        without.choices = UiChoices::default();
        self.refuse_silence(
            Silencer::Reset,
            &without,
            self.active_profile().as_ref(),
            self.project_profile().as_ref(),
        )?;
        self.apply_choices(UiChoices::default())?;
        let said = self.toggle_text("announce-choices-reset", &Args::new());
        self.announce_mode(said.as_deref());
        self.settings_effective()
    }

    /// Saves `choices`, makes them the explicit-UI-action layer and reconfigures the
    /// transport's outputs.
    fn apply_choices(&mut self, choices: UiChoices) -> Result<(), IpcError> {
        let mut settings = self.settings.clone();
        settings.choices = choices;
        self.change_settings(settings)?;
        self.session_prefs = crate::profile::choices_layer(&self.settings.choices);
        self.say_kept_speech();
        self.transport.configure(self.output_config())?;
        // B turns the braille line on or off at once, not at the next move (#513 review).
        self.send_cursor(None, false);
        Ok(())
    }

    fn announce_mode(&self, text: Option<&str>) {
        if let Some(text) = text {
            let mut announcement = Announcement::status(text, text);
            announcement.earcon = Some(EarconId::Mode);
            self.transport.announce(announcement);
        }
    }

    fn toggle_text(&self, id: &str, args: &Args) -> Option<String> {
        self.localizer.as_ref()?.format(id, args).ok()
    }
}
