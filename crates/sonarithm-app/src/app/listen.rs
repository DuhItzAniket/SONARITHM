// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The setup of listening to a live stream in the session ("Listen live"; ADR-0017):
//! `stream_fields`, `spec_live`, and which open streams the session's spec plays.

use super::App;
use crate::codes;
use crate::ipc::{IpcError, LiveMark, LiveSound, Reply, StreamFieldsInfo, StreamInfo};
use crate::listen::{self, Named};
use crate::profile::MarkPreference;

impl App {
    /// What stream `id`'s rows hold, with the suggested first sound.
    pub(super) fn stream_fields(&self, id: String) -> Result<Reply, IpcError> {
        Ok(Reply::StreamFields(self.fields_of(id)?))
    }

    fn fields_of(&self, id: String) -> Result<StreamFieldsInfo, IpcError> {
        let (reader, arrivals) = self.transport.stream_rows(id.clone())?;
        // A snapshot shares the rows, so the connection goes on while they are read.
        let rows = reader.read(sonarithm_data::StreamTable::snapshot);
        let playing = self.sound_played(&id)?;
        Ok(listen::describe(
            id,
            rows.as_ref(),
            &arrivals,
            self.preferred_mark(),
            playing,
        ))
    }

    /// What the session's spec lets be heard of stream `id`, if it plays that one and the
    /// setup can show it.
    fn sound_played(&self, id: &str) -> Result<Option<LiveSound>, IpcError> {
        let Reply::Streams { streams } = self.streams_reply(self.transport.stream_list()?) else {
            return Ok(None);
        };
        let plays = streams
            .iter()
            .any(|stream| stream.id == id && stream.playable);
        Ok(self
            .spec
            .as_deref()
            .filter(|_| plays)
            .and_then(listen::sound_of))
    }

    /// The profile's choice between single notes and a continuous sound (SDR-38).
    fn preferred_mark(&self) -> Option<LiveMark> {
        self.preferred_marks().map(|preferred| match preferred {
            MarkPreference::Discrete => LiveMark::Tone,
            MarkPreference::Continuous => LiveMark::Glide,
        })
    }

    /// The spec that plays an open stream, set as one undoable edit. The mode it changes is
    /// not said: listening says what starts ("Listen live" review by B05, 2026-12-26).
    pub(super) fn spec_live(
        &mut self,
        stream: &str,
        sound: Option<&LiveSound>,
    ) -> Result<Reply, IpcError> {
        let open = self
            .transport
            .stream_list()?
            .into_iter()
            .find(|open| open.id == stream)
            .ok_or_else(|| {
                IpcError::new(
                    &codes::UNKNOWN_STREAM,
                    format!("No open stream has the ID {stream}."),
                )
            })?;
        let named = Named {
            transport: open.transport,
            target: open.target,
            topic: open.topic,
        };
        let text = if let Some(sound) = sound {
            let fields = self.fields_of(stream.to_owned())?;
            // Without a mark, the one the setup would start with.
            let before = fields.suggested.as_ref().filter(|s| s.y == sound.y);
            let preferred = before.and_then(|s| s.mark).or(self.preferred_mark());
            listen::spec_text(&named, sound, &fields, preferred)?
        } else {
            let old = self.spec.as_deref().ok_or_else(|| {
                IpcError::new(&codes::NO_SPEC, "The session has no spec to keep.")
            })?;
            listen::with_source(old, &named)?
        };
        self.leave_tutorial();
        let reply = self.spec_set(text)?;
        if matches!(&reply, Reply::Spec(state) if state.undo_token.is_some()) {
            self.changed();
        }
        Ok(reply)
    }

    /// The open streams, each with whether the session's spec plays it.
    pub(super) fn streams_reply(&self, mut streams: Vec<StreamInfo>) -> Reply {
        let played = self.stream_played();
        for stream in &mut streams {
            stream.playable = played.as_ref().is_some_and(|named| {
                named.transport == stream.transport
                    && named.target == stream.target
                    && named.topic == stream.topic
            });
        }
        Reply::Streams { streams }
    }

    /// The rows received so far of the open stream the session's spec plays; `None` before
    /// the first, or when no such stream is open.
    pub(super) fn played_rows(&self) -> Result<Option<sonarithm_data::Snapshot>, IpcError> {
        let Reply::Streams { streams } = self.streams_reply(self.transport.stream_list()?) else {
            return Ok(None);
        };
        let Some(played) = streams.into_iter().find(|stream| stream.playable) else {
            return Ok(None);
        };
        let rows = self
            .transport
            .stream_reader(played.id)?
            .read(sonarithm_data::StreamTable::snapshot);
        Ok(rows.filter(|rows| rows.num_rows() > 0))
    }

    /// The stream the session's spec names, when `live_start` could play it as it is.
    fn stream_played(&self) -> Option<Named> {
        let (effective, _) = self.effective_spec(self.spec.as_deref()?).ok()?;
        crate::live::plan(&effective).ok()?;
        let spec = sonarithm_spec::parse(&effective).ok()?;
        Named::of(&spec.data.source)
    }
}
