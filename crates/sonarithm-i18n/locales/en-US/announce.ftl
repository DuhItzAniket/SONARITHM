# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0

### AUDAXIS announcements (keyboard-and-navigation §8, §11; 08 §4).
### An announcement is a list of parts in the listener's chosen order (A11Y-12). Each
### part is one message; announce-join puts two parts together, so the order stays
### configurable and every sentence still comes from the catalogue. Data names (series,
### categories, insight labels) and formatted values arrive as arguments.

# Joins two parts of one announcement: "28.7 degrees C. July 14".
announce-join = { $first }. { $rest }

## Parts

# A data name or a formatted value used as a part on its own.
announce-text = { $text }

# A range of values or x positions: "24.9 to 28.7 degrees Celsius".
announce-range = { $from } to { $to }

# The verbose value range of a series or segment.
announce-range-verbose = Range { $from } to { $to }

# A position among peers. Verbose names the level.
announce-position = { $index } of { $total }
announce-position-verbose =
    { $kind ->
        [series] Series { $index } of { $total }
        [segment] Segment { $index } of { $total }
        [point] Point { $index } of { $total }
        [insight] Insight { $index } of { $total }
        [axis] Axis { $index } of { $total }
       *[other] { $index } of { $total }
    }

# The level, spoken when it changes.
announce-level =
    { $kind ->
        [dataset] dataset
        [series] series
        [segment] segment
        [point] point
        [axes] axes
        [axis] axis
        [insights] insights
        [insight-group] insight type
        [insight] insight
        [filters] filters
        [filter] filter
       *[other] level
    }

# A point without a value (03 §5).
announce-missing = no value

# There is something here, but its text could not be made, for whatever reason. Said instead
# of silence, and shown on the braille line.
announce-not-worded = This place cannot be put into words.
# The same for the answer to a question about the data.
announce-answer-not-worded = The answer cannot be put into words.
# The same for an insight in a list.
announce-insight-not-worded = This insight cannot be put into words.
# The same for an alarm of a live stream: it is never dropped.
announce-alarm-not-worded = Alarm. It cannot be put into words.

# The lateral or go-to move landed on the nearest x, not the same x.
announce-nearest = nearest

# Values that are not stated plainly carry a qualifier (03 §4 rule 3, AGENTS rule 7).
announce-provenance =
    { $class ->
        [derived] derived from other values
        [synthetic] synthetic
        [cv_estimate] estimated from a chart image
        [ml_estimate] estimated by a machine-learning model
        [cloud_estimate] estimated by a cloud model
       *[other] estimated
    }
announce-provenance-terse =
    { $class ->
        [derived] derived
        [synthetic] synthetic
       *[other] estimated
    }
announce-provenance-confidence = { $qualifier }, confidence { $confidence }

# The estimates in a series or segment (C02-T09, 03 §4 rule 3): terse says whether all or
# some points are estimates; verbose says how many, from what, and the median confidence.
announce-estimated-terse =
    { $share ->
        [all] estimated
       *[some] partly estimated
    }
announce-estimated = { $estimated } of { $total } points { $qualifier }
announce-estimated-confidence = { $mix }, median confidence { $confidence }
# Where a series' reading is least certain, relative to the series (OD-07: no absolute cut-off).
announce-lowest-confidence = lowest confidence around { $x }, median { $confidence }

# A count of points.
announce-points =
    { $count ->
        [one] { $count } point
       *[other] { $count } points
    }

# The dataset summary (A11Y-01).
announce-series-count =
    { $count ->
        [one] { $count } series
       *[other] { $count } series
    }

announce-axis =
    { $axis ->
        [x] X axis
       *[y] Y axis
    }
announce-axes = Axes
announce-insight-count =
    { $count ->
        [0] No insights
        [one] { $count } insight
       *[other] { $count } insights
    }
# The same when the list ends before the data does. $to is the place where it ends, as x is
# said elsewhere.
announce-insight-count-cut =
    { $count ->
        [one] { $count } insight
       *[other] { $count } insights
    } up to { $to }, not all
# The insights of several kinds together, when the list of one of them ends early.
announce-insight-count-part =
    { $count ->
        [one] { $count } insight
       *[other] { $count } insights
    }, not all
announce-insight = Insight
# A periodicity insight's value: the period, in points of the series (play order).
announce-insight-period =
    { $count ->
        [one] every point
       *[other] every { $count } points
    }
announce-filters = Filters
announce-filter-state =
    { $included ->
        [yes] included
       *[no] excluded
    }

# Hints, verbose only, on the first visit to a kind of node.
announce-hint-explore = Press { $key } to explore
announce-hint-points = Press { $key } to explore points
announce-hint-insight = Press { $key } to go to the point

## Earcon text equivalents (keyboard §11, A11Y-08, A11Y-24)

announce-boundary =
    { $edge ->
        [first] First
        [last] Last
        [top] Top level
       *[bottom] No lower level
    }
announce-boundary-verbose =
    { $edge ->
        [first] First. Nothing further to the left
        [last] Last. Nothing further to the right
        [top] Top level. Nothing above
       *[bottom] No lower level
    }
announce-invalid =
    { $reason ->
        [one-series] No other series
        [not-in-series] Not in a series
        [no-values] No values
        [no-insights] No insights
        [not-found] Not found
        [no-landmark] No such landmark
        [all-excluded] Every series is filtered out
       *[other] Not available
    }
announce-invalid-verbose =
    { $reason ->
        [one-series] Not available: this dataset has one series
        [not-in-series] Not available: move into a series first
        [no-values] Not available: this series has no values
        [no-insights] Not available: this series has no insights
        [not-found] Not available: no point matches
        [no-landmark] Not available: this chart has no such landmark
        [all-excluded] Not available: every series is filtered out
       *[other] Not available here
    }

## Responses

# The current value on pause (A11Y-09).
announce-paused = Paused

# "Where am I" neighbours (keyboard §6).
announce-previous = Previous { $text }
announce-next = Next { $text }
announce-excluded =
    { $count ->
        [0] All series included
        [one] { $count } series excluded
       *[other] { $count } series excluded
    }

## Times

# A time of day from its zero-padded fields: "14:02:11".
announce-time = { $hours }:{ $minutes }:{ $seconds }
# A date with its time of day.
announce-date-time = { $date }, { $time }

## The spoken legend (SDR-18; sound-design §7.3)

announce-legend-x = X axis { $field }, { $range }
announce-legend-y = { $series }, { $range }
announce-legend-mapping =
    { $polarity ->
        [positive] Pitch from { $low } to { $high } hertz; higher values sound higher
        [negative] Pitch from { $low } to { $high } hertz; higher values sound lower
       *[other] Pitch from { $low } to { $high } hertz
    }
announce-legend-mode =
    { $mode ->
        [presentation] Presentation mode
       *[analysis] Analysis mode
    }
announce-legend-cues =
    { $ticks ->
        [yes]
            { $reference ->
                [yes] Ticks and reference tone on
               *[no] Ticks on
            }
       *[no]
            { $reference ->
                [yes] Reference tone on
               *[no] No context cues
            }
    }

## The explorer while listening to a live stream (ADR-0017 "Listen live"): what it would
## read is the data heard before.

announce-explorer-live = The explorer is not available while you listen live. Stop listening first.

## Queries (B03-T09; keyboard-and-navigation §7): answers about the series under the
## cursor. $series is its name, $value and $x a point's value and position, $from, $to and
## $span quantities with units.

announce-query-minimum = Minimum of { $series }: { $value } at { $x }
announce-query-maximum = Maximum of { $series }: { $value } at { $x }
announce-query-range = Range of { $series }: { $from } to { $to }, span { $span }
announce-query-value-at = At { $x }: { $value }
# Statistics of the query menu (C05-T06, keyboard §7): $series is the series, $points its
# value count as words ("365 points"), $value the statistic in the series' unit
# (a standard deviation of dates or instants is a duration).
announce-query-mean = Mean of { $series }, { $points }: { $value }
announce-query-median = Median of { $series }, { $points }: { $value }
announce-query-mode = Mode of { $series }: { $value }
# The mode when several values are as frequent; $ties lists the others.
announce-query-mode-ties = Mode of { $series }: { $value }, tied with { $ties }
# The mode with more ties than are named: $ties lists the first three, $others counts the rest.
announce-query-mode-ties-more =
    Mode of { $series }: { $value }, tied with { $ties } and { $others ->
        [one] { $others } other value
       *[other] { $others } other values
    }
announce-query-standard-deviation = Standard deviation of { $series }: { $value }
announce-query-sum = Sum of { $series }: { $value }
announce-query-count = Count of { $series }: { $points }
# $missing is how many rows have no value.
announce-query-count-missing = Count of { $series }: { $points } ({ $missing } missing)
# A count when every row is missing.
announce-query-count-none = Count of { $series }: no values ({ $missing } missing)
# A statistic that has no answer: $statistic names it, $reason says why.
announce-query-unavailable =
    { $statistic ->
        [mean] Mean
        [median] Median
        [mode] Mode
        [standard-deviation] Standard deviation
        [sum] Sum
       *[count] Count
    } of { $series }: { $reason ->
        [not-meaningful] not meaningful for continuous values
        [no-repeat] no value repeats
        [too-few] needs at least two values
        [not-additive] not meaningful, these values do not add up
        [non-finite] too large to compute
       *[no-values] no values
    }
# How many of the values a statistic used are estimates (03 §4).
announce-query-estimated = { $estimated } of them estimated

## Export (B03-T09): said when an export starts while the explorer's filters exclude a
## series, because exports render every series.

announce-export-all-series = Export includes all series; exclusions apply to playback only.

## The explorer's toggles (B03-T09, keyboard §5.5): T, S, B and V turn a modality on or
## off ($on is yes or no), and Shift+T switches the verbosity.

announce-modality-changed =
    { $modality ->
        [speech] Speech
        [sonification] Sonification
        [braille] Braille
       *[visual] Visual highlight
    } { $on ->
        [yes] on
       *[no] off
    }
announce-verbosity-changed =
    { $verbosity ->
        [verbose] Verbose announcements
       *[terse] Terse announcements
    }
# A toggle refused because nothing but the screen would be left (SNR-APP-094).
announce-modality-lockout = Speech, sonification and braille cannot all be off. Turn another one on first.
# A profile, a reset or a setting that would leave nothing to hear or feel (SNR-APP-094).
# $way is what the listener can do: sound (their own choice turned it off, S turns it on),
# profile (the profile itself turns all three off), reset or settings.
announce-outputs-refused =
    Nothing was changed: speech, sound and braille would all be off. { $way ->
        [sound] Turn the sound on first.
        [reset] Choose another profile first.
        [settings] Leave one of them on.
       *[profile] Choose a profile that leaves one of them on.
    }
announce-choices-reset = Toggles reset to your profile's defaults.

## Mode changes (B05-T06; SDR-36, sound-design §2): said with E-MODE whenever an edit
## changes the spec's mode. $mode is analysis, presentation or monitoring; $quantized is yes
## when the spec sets music.quantize, the only case in which pitch is quantized, so the
## verbose form claims it only then.

announce-mode-changed =
    { $mode ->
        [presentation] Presentation mode.
        [monitoring] Monitoring mode.
       *[analysis] Analysis mode.
    }
announce-mode-changed-verbose =
    { $mode ->
        [presentation]
            { $quantized ->
                [yes] Presentation mode. Pitch is quantized to a scale; values are approximate.
               *[no] Presentation mode. Musical settings may change how values sound.
            }
        [monitoring] Monitoring mode. For background awareness of live data.
       *[analysis] Analysis mode. Pitch is continuous, for reading exact values.
    }

## Audio output (B01-T08, HS-05): the device changed or failed. $device is the new device's
## name; $detail is the system's message; $paused is yes when playback was paused by it.

announce-audio-device-changed =
    { $paused ->
        [yes] Audio device changed to { $device }. Playback is paused.
       *[no] Audio device changed to { $device }.
    }
# Another output was chosen in Preferences while a sound played.
announce-audio-output-chosen = Audio output changed. Playback is paused.
announce-audio-lost =
    { $paused ->
        [yes] Audio output stopped: { $detail }. Playback is paused.
       *[no] Audio output stopped: { $detail }.
    }

## Notes sent to other programs (C04-T09): said once when it ends by itself. Where they went to
## is never said.

announce-live-output-failed =
    { $kind ->
        [osc] OSC output stopped, because the notes could not be sent.
       *[midi] MIDI output stopped, because its device does not answer.
    }
announce-live-output-other-data =
    { $kind ->
        [osc] OSC output stopped, because this is other data than before.
       *[midi] MIDI output stopped, because this is other data than before.
    }
announce-live-output-too-many = MIDI output stopped: this sound has more than 15 notes at once, which MIDI cannot send.

## Data files (F-254): numbers such as 1,234 that could be 1234 or 1.234 were kept as text.
## $name is the file's name alone, $field the first such column and $more how many others
## there are. The app has no setting for it, so the message says what to do with the file.
## 1,234 and 1.234 are examples of what the file holds: they stay as they are in every
## language.

announce-unsettled-numbers =
    In { $name }, { $more ->
        [0] numbers in { $field }
        [one] numbers in { $field } and one more column
       *[other] numbers in { $field } and { $more } more columns
    } such as 1,234 could mean 1234 or 1.234, so SONARITHM keeps them as text. To hear them, write them in the file as 1234 or 1.234, then open the file again.

## Projects (RFC-0008 §6): a linked dataset was checked and relinked. $name is its file name
## alone. Relinking is not on the undo history, so the announcement says how to undo it.

announce-dataset-relinked = { $name } is relinked. Save the project to keep it, or close without saving to undo.
