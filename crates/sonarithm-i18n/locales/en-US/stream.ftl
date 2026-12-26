# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0

### Live stream notices (keyboard-and-navigation §9.1, A11Y-16; B06-T05). The app core
### speaks at most one notice per stream every few seconds and sums up the events since
### the last one. $stream is the stream's name as the user knows it (its file or address);
### $detail is the stream's own words for an error.

## One event

stream-connected = { $stream } connected
stream-disconnected = { $stream } disconnected, reconnecting
stream-error = { $stream } error: { $detail }
stream-alarm = Alarm: { $stream }, { $detail }
stream-event = { $stream }: { $detail }
# The $detail of stream-error when a followed file now has other columns, said once.
stream-columns-changed = the file's columns have changed. Connect to it again to use the new ones.
# The $detail of stream-error when a followed file holds numbers such as 1,234, said once.
# $field is the first such column and $more how many others there are. 1,234 and 1.234 are
# examples of what the file holds: they stay as they are in every language.
stream-unsettled-numbers =
    { $more ->
        [0] numbers in { $field }
        [one] numbers in { $field } and one more column
       *[other] numbers in { $field } and { $more } more columns
    } such as 1,234 could mean 1234 or 1.234, so they are not used. Have them written as 1234 or 1.234, then connect again.

## A summary of several events of one kind within $seconds seconds. $kind selects the
## kind: threshold, anomaly, connected, disconnected, error or alarm.

stream-summary = { $stream }: { $count } { $kind ->
        [threshold] { $count ->
            [one] threshold event
           *[other] threshold events
        }
        [anomaly] { $count ->
            [one] anomaly
           *[other] anomalies
        }
        [connected] { $count ->
            [one] connection
           *[other] connections
        }
        [disconnected] { $count ->
            [one] disconnection
           *[other] disconnections
        }
        [error] { $count ->
            [one] error
           *[other] errors
        }
       *[other] { $count ->
            [one] alarm
           *[other] alarms
        }
    } in { $seconds ->
        [one] { $seconds } second
       *[other] { $seconds } seconds
    }

## Listening to a live stream (ADR-0017 "Listen live"). $stream is its name.

# Listening has started and no data has come yet.
stream-live-waiting = Waiting for data from { $stream }.
# Said just before the first sound, which waits for it. $seconds is how far the sound is
# behind the newest data; $lifted is whether filters were on, which listening turns off.
stream-live-started =
    { $lifted ->
        [yes]
            Listening live to { $stream }, about { $seconds ->
                [one] { $seconds } second
               *[other] { $seconds } seconds
            } behind. Filters are off.
       *[no]
            Listening live to { $stream }, about { $seconds ->
                [one] { $seconds } second
               *[other] { $seconds } seconds
            } behind.
    }
stream-live-stopped = Stopped listening to { $stream }.
# Once each time data stops coming while the stream is connected.
stream-live-quiet = No new data from { $stream }.
# Said once for each end, while the sound plays, and shown beside the stream: many values are
# outside the range that is heard. $field is the value that is heard, $low and $high its range.
# $side is whether they are below it, above it or both. $better is whether a new setup would
# suggest a range that holds most of them. The command is the one named by
# command-stream-set-up. "Sound the same" and not "as the lowest note", because low values can
# be the high notes. Short, because the sound is lowered meanwhile.
stream-live-out-of-range =
    Many values of { $field } are { $side ->
        [below] below the range you hear, { $low } to { $high }, and sound the same.
        [above] above the range you hear, { $low } to { $high }, and sound the same.
       *[both] below or above the range you hear, { $low } to { $high }. Those below sound the same, and so do those above.
    }{ $better ->
        [yes] { " " }To change the range, use "Set up live listening…" in the command palette.
       *[no] { "" }
    }
# Said once for a listening, while the sound plays: rows came or left faster than they could
# be played.
stream-live-not-played = Some values from { $stream } were not played, because the sound was too far behind.
# The newest data cannot be played. $problem says why in a sentence; $before is whether
# sound from before goes on.
stream-live-failed =
    { $before ->
        [yes] Live sound: { $problem } Playing what came before.
       *[no] Live sound: { $problem }
    }
