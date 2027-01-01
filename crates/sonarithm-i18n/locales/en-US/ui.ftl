# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0

### Desktop UI text. Components never contain user-facing literals; the
### sonarithm/no-literal-ui-string lint enforces it (coding-standards §12.7).

ui-product-name = { -product-name }
# The global command that silences all output (keyboard-and-navigation §5.1).
ui-stop-all-audio = Stop all audio
ui-command-palette = Command palette

## Application frame (B01-T03; the full frame comes with B02-T06).

ui-region-workspace = Workspace
ui-workspace-empty = No dataset is open.
ui-starting = Starting SONARITHM…
# The app core could not be reached; $detail is the app core's message.
ui-start-failed = SONARITHM could not start. { $detail }

## Commands and controls (B02-T04). Labels name the thing or the action with a verb, in
## sentence case (design-language §12).

ui-transport = Transport
ui-play = Play
ui-pause = Pause
ui-stop = Stop
ui-loop = Loop
# Beside Play and as its description while there is no compiled sound; also said when Play is
# pressed. $reason is what is missing: no open data, no spec, or a spec not yet compiled.
ui-transport-nothing =
    { $reason ->
        [no-data] Nothing to play yet. Open a file first.
        [not-compiled] Nothing to play yet. Apply the spec in the Spec tab first.
        [stream] This project plays a live stream. "Listen live" in the command palette starts it.
       *[no-spec] Nothing to play yet. Use "Choose what to hear" in the File menu.
    }
# Scrubbing without a drag (B06-T06; A11Y-26): steps and a typed time.
ui-seek-back = Back 5 seconds
ui-seek-forward = Forward 5 seconds
ui-go-to-time = Go to time…
ui-go-to-time-title = Go to a time
ui-go-to-time-field = Time
ui-go-to-time-note = Seconds, or minutes and seconds such as 1:15, from { $from } to { $to } seconds.
ui-go-to-time-invalid = Type seconds, or minutes and seconds such as 1:15.
ui-go-to-time-outside = Choose a time from { $from } to { $to } seconds.
ui-go-to-time-action = Go
# The playback speed (FR-050): the button, its menu's items and what is said after a change.
# The button does not start with "Play", which is another button (WCAG 2.5.3).
# $speed is how many times as fast as compiled, 0.25 to 4; 1 is the Score as it is.
ui-speed =
    { $speed ->
        [1] Speed: normal
       *[other] Speed: { $speed } times
    }
ui-speed-option =
    { $speed ->
        [1] Normal
       *[other] { $speed } times
    }
ui-speed-is =
    { $speed ->
        [1] Playback speed normal
       *[other] Playback speed { $speed } times normal
    }
# The heading over the menu's items.
ui-speed-pitch = Pitch stays the same, except for audified data
# Faster or Slower at the last step.
ui-speed-fastest = Playback speed { $speed } times normal, the fastest
ui-speed-slowest = Playback speed { $speed } times normal, the slowest
# Why the speed is unavailable: shown beside the button, and said when it is pressed.
ui-speed-live = The playback speed cannot be changed while a live stream is heard.
ui-speed-failed = The playback speed could not be changed.
# Said once after each seek.
ui-transport-at = At { $seconds } seconds
# A control's name with its shortcut, for tooltips; $name is the name, $key the binding.
ui-name-with-shortcut = { $name } ({ $key })
ui-menu-file = File
ui-open-file = Open file…
ui-export-audio = Export audio…
ui-recent-files = Recent files
ui-close-window = Close window
ui-modalities = Modalities
ui-modality-sonification = Sonification
ui-modality-speech = Speech
ui-modality-braille = Braille
ui-tab-plot = Plot
ui-tab-table = Table
ui-tab-spec = Spec
ui-tab-points = Points
# Confirmation dialog; buttons are verbs, never Yes and No (design-language §12 rule 5).
ui-discard-title = Discard unsaved changes?
ui-discard-body = { $name } has unsaved changes. They are lost if you discard them.
ui-discard = Discard
ui-cancel = Cancel
ui-section-channels = Channels
ui-section-context = Context cues

## Data components (B02-T05).

ui-project = Project
ui-tree-fields = Fields
ui-tree-tracks = Tracks
ui-data-table = Data table
ui-reference-frequency = Reference frequency
ui-duration = Duration
ui-scale = Scale
ui-scale-linear = Linear
ui-scale-log = Logarithmic
ui-concept = Concept
ui-concept-temperature = Temperature
ui-concept-price = Price
ui-concept-count = Count
ui-announcement-parts = Announcement parts
ui-part-value = Value
ui-part-position = Position
ui-part-series = Series
# Reordering a list item without dragging (design-language §11); $name is the item.
ui-move-up = Move { $name } up
ui-move-down = Move { $name } down
ui-reorder = Reorder { $name }
# A number outside its field's range; $low and $high are the limits with their unit.
ui-error-out-of-range = Enter a value from { $low } to { $high }.

## Data table (B04-T05; keyboard-and-navigation §5.6). The table holds a window of rows at a
## time; the range says where those rows sit in the whole table.

# The table's name; $name is the dataset.
ui-table-label = Rows of { $name }
# The loaded rows; $from, $to and $total are row numbers.
ui-table-rows = Rows { $from } to { $to } of { $total }
ui-table-loading = Loading rows…
ui-table-no-rows = The dataset has no rows.
ui-table-row-number = Row
ui-table-provenance = Provenance
# A column header with its unit; $name is the field and $unit its symbol.
ui-table-heading-unit = { $name } ({ $unit })
# Values stated plainly (03 §4 rule 3); estimates use announce-provenance, as speech does.
ui-table-provenance-plain =
    { $class ->
        [vector] calibrated
        [user_edited] edited
       *[other] exact
    }
ui-table-no-value = no value
# A value that is there and that a cell cannot show. $kind is what it is.
ui-table-not-shown =
    { $kind ->
        [list] list, not shown
        [record] record, not shown
        [raw] raw data, not shown
       *[other] value of another type, not shown
    }
ui-table-yes = yes
ui-table-no = no
# Said after a sort; $field is the column header.
ui-table-sorted-ascending = Sorted by { $field }, ascending
ui-table-sorted-descending = Sorted by { $field }, descending
# The rows asked for could not be read; the table stays where it is. $row is the row the
# person is on. May be followed by one of the ui-table-unread-* reasons.
ui-table-rows-unread-on-row = Rows { $from } to { $to } could not be read. You are still on row { $row }.
# The same when the person is on no row: on a column header, or elsewhere.
ui-table-rows-unread = Rows { $from } to { $to } could not be read.
# No rows at all could be read, so there is no table to show; with ui-table-try-again.
ui-table-unread = The table could not be read.
ui-table-try-again = Try again
ui-table-unread-closed = The dataset is no longer open.
ui-table-unread-provenance = The columns that say where the values came from are not valid.
ui-table-unread-column = The column the rows are sorted by cannot be used.
ui-go-to-row = Go to row
ui-go-to-row-number = Row number
ui-go-to-row-action = Go
# "Find in the table" (Ctrl+F or Cmd+F, then F3 and Shift+F3; keyboard §5.18).
ui-find-title = Find in the table
ui-find-text = Find
ui-find-hint = Text matches part of a cell. A number matches the whole value. Row numbers and provenance are not searched.
ui-find-in = Look in
ui-find-all-fields = All fields
ui-find-action = Find
ui-find-searching = Searching…
ui-find-empty = Type what to find first.
# $limit is a number of characters.
ui-find-too-long = This text is too long. Search for at most { $limit } characters.
# $where is whether one field was searched or all of them, $field the heading of that one, and
# $text what was typed.
ui-find-none =
    { $where ->
        [field] No cell in { $field } matches { $text }.
       *[all] No cell matches { $text }.
    }
# Said once the found cell has the focus and has been read. $index is which match it is, in the
# order of the table, and $total how many there are. $wrapped is whether the search went past
# an end of the table, and which way it went.
ui-find-match =
    { $wrapped ->
        [forward] Match { $index } of { $total }, from the top again.
        [backward] Match { $index } of { $total }, from the end again.
       *[no] Match { $index } of { $total }.
    }
ui-find-only = This is the only match.
ui-find-failed = The table could not be searched.

## The cursor (B04-T06, B03-T09; 08 §1). Level words name the breadcrumb's levels; $name is
## a data name, shown as it is, and empty for a group (axes, insights, filters). A level
## this build does not know shows its name alone.

ui-cursor-trail = Cursor position
ui-cursor-step =
    { $kind ->
        [dataset] Dataset { $name }
        [series] Series { $name }
        [segment] Segment { $name }
        [point] Point { $name }
        [axes] Axes
        [axis] Axis { $name }
        [insights] Insights
        [insightGroup] Insights { $name }
        [insight] Insight { $name }
        [filters] Filters
        [filter] Filter { $name }
       *[other] { $name }
    }
# A series the explorer's filters took out (B03-T09; keyboard-and-navigation §3); $name is
# its data name.
ui-cursor-excluded = { $name } excluded from playback and view

## Preferences › Keyboard (B03-T09; keyboard-and-navigation §13). $name is a command's
## name, $keys a key combination as shown, $other another command's name.

ui-braille = Braille
ui-braille-cells = Braille display cells
ui-braille-cells-note = A web page cannot read your display's size. Leave this empty and the screen reader pans the line; set it and the line is fitted to the display, whole parts only.

## The braille line (B03-T10; keyboard-and-navigation §10, §14). $mode is review or
## sparkline.

ui-braille-line =
    { $mode ->
        [sparkline] Braille sparkline
       *[review] Braille line
    }
ui-braille-hint =
    { $mode ->
        [sparkline] One cell per point of the segment; a routing key moves the cursor to that point. Shift+B in the chart explorer shows the review line.
       *[review] The cursor's value and position. Shift+B in the chart explorer shows a sparkline of the segment.
    }
# Said after Shift+B.
# The braille field with no line (#513 review): it stays, so the focus never falls to the
# page.
ui-braille-off = Off. B in the chart explorer turns it on.
ui-braille-waiting = No point yet. Move the cursor onto the chart.
# Preferences › Braille: the same choice as B in the chart explorer.
ui-braille-output = Braille output
ui-braille-mode-changed =
    { $mode ->
        [sparkline] Braille sparkline
       *[review] Braille review line
    }

ui-keyboard = Keyboard
ui-single-keys = Single-key commands in the chart explorer
ui-single-keys-note = Off: letters do nothing in the explorer. Arrows, Home, End and the Page keys still work, and every command stays in the menus and the palette.
ui-keys-preset-default = Use the default keys
ui-keys-preset-no-single = No single-key commands
ui-keys-caption = Every command and its keys. Keys are saved in your settings, never in a project.
ui-keys-command = Command
ui-keys-keys = Keys
ui-keys-actions = Change
ui-keys-change = Change…
ui-keys-change-for = Change keys for { $name }
ui-keys-reset = Reset
ui-keys-reset-for = Reset keys for { $name }
ui-keys-recorder = New keys
ui-keys-press = Press the new keys. Tab moves on and Escape cancels.
ui-keys-refused =
    { $keys } cannot be used: { $rule ->
        [KB-02] single keys work only in the chart explorer
        [KB-03] a screen reader uses it
        [KB-04] it conflicts with a keyboard layout or a screen reader
       *[reserved] it is reserved
    }.
ui-keys-shadows = { $keys } is already used by { $other }. Save to give it to both; the one listed first runs.
ui-keys-free = { $keys } is free.
ui-keys-save = Save

## The chart explorer (B03-T09; 08 §5, keyboard-and-navigation §4, §5.5). $name is the
## dataset's name, shown as it is.

ui-explorer-label = Chart explorer, { $name }
# $keys is the key for help as it is bound now, such as F1, or `none`.
ui-explorer-hint =
    { $keys ->
        [none] Arrow keys move through the chart.
       *[other] Arrow keys move through the chart. Press { $keys } for help.
    }
# Instead of the hint, and said when a key does nothing: $reason as for Play, or that the
# sound is still that of data opened earlier; $name is the dataset shown.
ui-explorer-nothing =
    { $reason ->
        [no-data] Nothing to explore yet. Open a file first.
        [not-compiled] Nothing to explore yet. Apply the spec in the Spec tab first.
        [stream] There is nothing to explore: this project plays a live stream.
        [live] The explorer is not available while you listen live. Stop listening first.
        [other-data] The arrow keys explore the data that plays now, not { $name }. Choose what to hear to change that.
       *[no-spec] Nothing to explore yet. Choose what to hear first.
    }
ui-explorer-start = At the dataset
ui-explorer-go-to = Go to an x value
ui-explorer-go-to-value = X value
ui-explorer-go-to-action = Go
# On an x axis of dates or instants ($kind: `date` or `instant`), typed as a calendar has them.
ui-explorer-date = Date
ui-explorer-instant = Date and time
ui-explorer-date-hint =
    { $kind ->
        [instant] Such as 2026-01-31 14:30. Without a time, midnight.
       *[date] Such as 2026-01-31: the year, the month and the day.
    }
ui-explorer-date-invalid =
    { $kind ->
        [instant] This is not a date and time. Type it as 2026-01-31 14:30.
       *[date] This is not a date. Type it as 2026-01-31.
    }
ui-explorer-find = Find a value
ui-explorer-find-value = Value
ui-explorer-find-action = Find
# When the explorer's keys move through other data than the data shown; $name is a file.
ui-explorer-find-in = This searches { $name }, the data that plays now.
ui-explorer-number-needed = Type a number first.
# Ctrl+F or Cmd+F where there is nothing to search, or not yet. $place is the tab shown, or
# `elsewhere` for the top bar, Project, the Inspector and Status; `no-rows` is the Table tab
# without data, and `not-started` anywhere before the app is ready or when it cannot start.
ui-find-refused =
    { $place ->
        [points] Find does not work in the Points tab yet.
        [no-rows] There are no rows to search.
        [not-started] There is nothing to search: SONARITHM has not started.
       *[elsewhere] There is nothing to search here. Find works in the Plot, Table and Spec tabs.
    }
# The query menu (Q; keyboard §7): answers are announced and never move the cursor.
ui-explorer-query = Ask
ui-query-summary = Summary
ui-query-minimum = Minimum
ui-query-maximum = Maximum
ui-query-range = Range
ui-query-value-at = Value at x…
# The query menu's groups (keyboard §7): answers read on the plot, and statistics computed
# from the table by ECHOMETRIC (C05-T06).
ui-query-section-values = Values
ui-query-section-statistics = Statistics
ui-query-mean = Mean
ui-query-median = Median
ui-query-mode = Mode
ui-query-standard-deviation = Standard deviation
ui-query-sum = Sum
ui-query-count = Count
ui-explorer-value-at = Value at an x value
ui-explorer-value-at-action = Ask
# The cursor's row in the dataset's own order, from 1; $index is a number.
ui-cursor-row = Data row { $index }
ui-cursor-none = No row is selected.
# The Plot tab's image name and description (A11Y-01): $field is the y column's header and $text
# the x column's; $name is the dataset and $total its row count.
ui-plot-label = { $field } against { $text } in { $name }
ui-plot-description = { $total } rows. The Table tab lists every value, and the cursor readout gives the selected row.
ui-plot-no-fields = This dataset has no two numeric fields to plot.
# The plot's zoom and pan toolbar (B04-T07), and the x range it shows: $field is the x
# column's header, $from and $to are numbers.
ui-plot-view = Plot view
ui-plot-range = Showing { $field } from { $from } to { $to }

## Application frame (B02-T06; design-language §4, keyboard-and-navigation §3).

ui-region-inspector = Inspector
ui-region-status = Status
ui-region-switcher = Regions
# A collapsed region's only control, kept in the F6 cycle; $name is the region.
ui-expand-region = Expand { $name }
# A window splitter's name; $name is the region it resizes.
ui-resize-region = Resize { $name }
# A splitter's value; $value is a width in CSS pixels.
ui-width-pixels = { $value } pixels
ui-tab-announcements = Announcements
ui-tab-diagnostics = Diagnostics
ui-tab-checks = Checks
ui-tab-streams = Streams
ui-tab-tutorial = Tutorial
# Two announcements spoken together, when the first ends its own sentence (announce-join
# adds the stop otherwise).
ui-announcements-join = { $first } { $rest }
ui-no-announcements = No announcements yet.
ui-no-diagnostics = No diagnostics.
ui-inspector-empty = Nothing is selected.

## Preferences (B01-T08). The volume note says in words what the slider does not do.

ui-preferences = Preferences
ui-audio = Audio
ui-output-device = Output device
ui-system-default-device = System default
# The output chosen was refused (F-304). $name is the one chosen, $device the one that stays.
ui-output-device-gone = { $name } is no longer available.
ui-output-device-gone-kept = { $name } is no longer available. The output device is still { $device }.
ui-output-device-failed = SONARITHM could not switch the output to { $name }.
ui-sonification-volume = Sonification volume
ui-volume-note = Sets the level of SONARITHM's sound only; the system volume does not change.
# ADR-0016, B04-T04: a latency measured for the selected device, used for the playhead.
ui-output-latency = Measured output latency
ui-output-latency-note = For the selected device, from a loopback or cable test. The playhead uses it instead of the system's estimate; leave it empty to use the estimate.
ui-display = Display
ui-theme = Theme
ui-theme-note = A Windows contrast theme always wins over this setting.
ui-theme-system = Same as the system
ui-theme-light = Light
ui-theme-dark = Dark
ui-theme-high-contrast-light = High contrast, light
ui-theme-high-contrast-dark = High contrast, dark
ui-gpu-high-performance = Use the high-performance GPU for plots
ui-gpu-restart-hint = Takes effect after a restart.
ui-gpu-unavailable = Only Windows lets SONARITHM choose the GPU; this system makes its own choice.
# Said and shown at start-up when the GPU setting could not be applied (B04-T02).
ui-gpu-fallback = The high-performance GPU setting will apply after SONARITHM is fully closed and started again.

## Notices about the settings (ADR-0017 "Settings notices"; F-239). One message for each
## `kind` of a `SettingsNotice`: what was lost and what is used now. $kept is yes or no, and
## $name is the kept copy's file name, never a path. That changes last only until the app
## closes is said here, once, and not at each change.

# The heading over the notices in the Status region, and the button that removes one.
ui-settings-notices = Notices about your settings
ui-dismiss = Dismiss
ui-settings-restored =
    { $kept ->
        [yes] Your settings file was damaged. Your last good copy is in use, so your latest changes may be missing. The damaged file was kept as { $name }.
       *[no] Your settings file was damaged. Your last good copy is in use, so your latest changes may be missing. SONARITHM could not keep a copy of the damaged file, so it has not replaced it. Changes you make to settings last only until SONARITHM closes.
    }
ui-settings-reset =
    { $kept ->
        [yes] Your settings file could not be used, so SONARITHM is using its default settings. The volume starts low. Your old file was kept as { $name }.
       *[no] Your settings file could not be used, so SONARITHM is using its default settings. The volume starts low. SONARITHM could not keep a copy of your old file, so it has not replaced it. Changes you make to settings last only until SONARITHM closes.
    }
ui-settings-newer = Your settings come from a newer version of SONARITHM. This version is using its default settings and has left your file alone. The volume starts low. Changes you make to settings last only until SONARITHM closes. Update SONARITHM to use your own settings.
ui-settings-unreadable = Your settings file could not be read, perhaps because another program is using it. SONARITHM is using its default settings and has left your file alone. The volume starts low. Changes you make to settings last only until SONARITHM closes.
# $commands is a list of command names and $count how many.
ui-settings-keys-refused =
    { $count ->
        [one] This command lost its own keys, because the keys are reserved: { $commands }. Set new keys in Preferences, Keyboard.
       *[other] These commands lost their own keys, because the keys are reserved: { $commands }. Set new keys in Preferences, Keyboard.
    }
ui-settings-project-keys = This project sets its own keys. They are not used, because a project cannot change your keyboard. Set keys in Preferences, Keyboard.
# A project, or the user's own settings and profile, turn speech, sound and braille all off
# (SNR-APP-094). $project is yes or no.
ui-settings-speech-kept =
    { $project ->
        [yes] This project turns speech, sound and braille all off.
       *[no] Your settings and your profile turn speech, sound and braille all off.
    } Speech stays on, so that the app can still tell you what it does. Turn the sound on to hear the data.
ui-settings-not-saved = Your settings could not be saved. Changes you make to settings last only until SONARITHM closes.

## Functions (C03-T08b; ADR-0017 "Functions"). Expressions and numbers are data, shown as
## they are; the critical points' own text comes from the app core.

ui-function-new = New function
ui-function-expression = Expression in x
ui-function-expression-hint = For example x^2 - 1 or sin(x) / x.
# $text is the expression as the app core reads it (its canonical form).
ui-function-reads-as = Reads as: { $text }
# Why the expression cannot be used, for an error with no place in the text, such as a
# budget or a variable count. (An error with a place is the app core's own message, which
# already says where reading stopped.)
ui-function-expression-refused = The expression cannot be used: { $detail }
# When the app core gives no reason.
ui-function-expression-unreadable = The expression does not read.
# A number field left empty when Open is pressed; $name is the field's label.
ui-function-number-needed = Enter a number for { $name }.
# A name in the expression without a value, at character $at. The button that gives it one
# comes next in the dialog, and then the field with the value.
ui-function-unknown = { $name } is not known (at character { $at }). Check the spelling, or set a value for it with the next button.
ui-function-unknown-too-many = { $name } is not known (at character { $at }). Check the spelling. No more than { $count } names can have a value.
ui-function-set-value = Set a value for { $name }
ui-function-value-of = Value of { $name }
ui-function-from = From x
ui-function-to = To x
ui-function-domain-hint = The x range the function is sampled over.
# How the range is divided into samples: by their number, or by the distance between them.
ui-function-sampling = Sampling
ui-function-by-samples = Number of samples
ui-function-by-step = Step in x
ui-function-samples = Samples
ui-function-step = Step in x
ui-function-step-hint = The distance from one sample to the next.
ui-function-open = Open the function
# Said once, and shown in the dialog, when opening the function takes longer than a second.
ui-function-computing = Computing the function…
ui-function-section = Function
ui-function-points = Critical points
ui-function-points-none = No critical points in this range.
# Said when a listed feature covers no single row, such as a horizontal asymptote; $name is
# its text.
ui-function-no-row = { $name } has no row to go to.
ui-audify-section = Audification calculator
ui-audify-k = Speed-up k
ui-audify-k-hint = How many times faster than the data's own rate the series plays.
# The same when the listener set the k; the app chooses one while the field is empty.
ui-audify-k-hint-typed = { ui-audify-k-hint } You set this one, for this data only. Empty the field to use the app's own.
ui-audify-seismic = Use the seismic speed-up (k = 2200)
ui-audify-readout = Audification readout
ui-audify-duration = Duration
ui-audify-band = Band
ui-audify-audible = Audible part
# $value is a duration in seconds.
ui-audify-seconds = { $value } s
# $low and $high are frequencies in hertz.
ui-audify-hertz-range = { $low } to { $high } Hz
ui-audify-audible-none = None
# Said once when k is committed, not while typing: $k the speed-up, $seconds how long the
# series plays, $low to $high its band, and $audibleLow to $audibleHigh the audible part.
ui-audify-summary = k { $k }: { $seconds } s, { $low } to { $high } Hz, audible { $audibleLow } to { $audibleHigh } Hz
# The same when none of the band is audible.
ui-audify-summary-inaudible = k { $k }: { $seconds } s, { $low } to { $high } Hz, none of it audible
# Beside the duration, when it is shorter than 0.2 s; the second is the summary with it.
ui-audify-short = Very short: it may be heard as a click.
ui-audify-summary-short = { ui-audify-summary }. { ui-audify-short }
ui-audify-partly = Part of the band is outside 20 Hz to 20 kHz, so not all of it will be heard.
ui-audify-will-not-compile = Will not compile: the whole band is outside 20 Hz to 20 kHz. Choose another speed-up.
# $detail is the app core's message.
ui-audify-unavailable = The calculator cannot read this dataset. { $detail }
# Applying the readout's k to a track of the spec (C03-T08c); $track is the track's id.
ui-audify-apply = Apply k to the track
ui-audify-apply-to = Apply k to track { $track }
ui-audify-apply-track = Track
ui-audify-apply-edit = Set the speed-up of { $track }
ui-audify-applied = Track { $track } now plays at speed-up k { $k }.
# The same while a live stream is heard, which a compile would end; and when the spec, which has
# the speed-up now, does not compile: $cause is the app core's message.
ui-audify-set = The speed-up of track { $track } is set to k { $k }.
ui-audify-set-not-compiled = { ui-audify-set } No sound could be made with it. { $cause }
ui-audify-apply-refused = The speed-up was not applied. { $detail }
# The button when the spec has no audification of the shown data (F-324), and what it will do,
# read with it. $field is the series, $k the speed-up and $replaces whether the project has a
# spec already.
ui-audify-make = Make an audification
ui-audify-make-summary =
    { $replaces ->
        [yes] Plays { $field } as one sound at speed-up k { $k }. This replaces the project's spec; Undo brings the old spec back.
       *[no] Plays { $field } as one sound at speed-up k { $k }.
    }
# What is said once it is made; $duration is its length.
ui-audify-made =
    { $replaces ->
        [yes] Ready to play: { $field } as an audification, { $duration }. The old spec was replaced; Undo brings it back.
       *[no] Ready to play: { $field } as an audification, { $duration }.
    }
ui-audify-apply-blocked = This speed-up will not compile, so it cannot be applied.

## Commands (B02-T07; keyboard-and-navigation §5). Names say what the command does.

command-app-palette = Show the command palette
command-file-new = New project
command-file-open = Open a project, data or chart file…
command-file-open-recent = Open a recent project…
command-file-save = Save the project
command-file-save-as = Save the project as
command-file-export = Export audio
command-data-new-function = New function…
command-data-quick-spec = Choose what to hear…
command-data-relink = Check and relink linked data…
command-edit-undo = Undo
command-edit-redo = Redo
command-edit-find = Find in this region
command-app-preferences = Preferences
command-help-context = Help for the focused element
command-help-keyboard = Keyboard shortcuts here
command-view-zoom-in = Zoom in
command-view-zoom-out = Zoom out
command-view-zoom-reset = Reset zoom
command-view-pan-left = Pan left
command-view-pan-right = Pan right
command-view-focus-explorer = Go to the chart explorer
command-view-announcements = Show the announcement history
command-view-checks = Go to the checks
command-transport-play-pause = Play or pause
command-transport-stop = Stop
command-transport-loop = Loop on or off
command-transport-back = Back 5 seconds
command-transport-forward = Forward 5 seconds
command-transport-go-to-time = Go to a time…
command-transport-faster = Play faster
command-transport-slower = Play slower
command-transport-normal-speed = Play at normal speed
command-transport-stop-all = Stop all audio
command-transport-level = Say whether sound goes out, and its level
command-transport-louder = Louder
command-transport-softer = Softer
command-tutorial-start = Start the tutorial from its first step
command-tutorial-continue = Continue the tutorial
command-tutorial-show = Go to the tutorial
command-tutorial-say-step = Say the step of the tutorial again
command-view-next-region = Next region
command-view-prev-region = Previous region
command-view-menu-bar = Go to the menu bar
command-view-context-menu = Context menu
command-view-toggle-region = Collapse or expand this region
command-table-go-to-row = Go to row…
command-table-find = Find in the table…
command-table-find-next = Find the next match
command-table-find-previous = Find the previous match
# The chart explorer (B03-T09; keyboard-and-navigation §4.2, §5.4, §5.5).
command-nav-next = Next at this level
command-nav-previous = Previous at this level
command-nav-jump-forward = Jump forward 10 percent
command-nav-jump-back = Jump back 10 percent
command-nav-first = First at this level
command-nav-last = Last at this level
command-nav-into = Into the next level
command-nav-activate = Describe, toggle or go into
command-nav-out = Out to the level above
command-nav-next-series = Next series
command-nav-previous-series = Previous series
command-nav-maximum = Go to the maximum
command-nav-minimum = Go to the minimum
command-nav-next-insight = Next insight
command-nav-previous-insight = Previous insight
command-nav-x-axis = Go to the x axis
command-nav-y-axis = Go to the y axis
command-nav-insights = Go to the insights
command-nav-filters = Go to the filters
command-nav-dataset = Go to the dataset
command-nav-go-to = Go to an x value…
command-nav-find-value = Find a value…
command-nav-where-am-i = Where am I
command-nav-repeat = Repeat the last announcement
command-query-menu = Ask about this series…
command-help-explorer = Help for the chart explorer
command-mod-speech = Speech on or off
command-mod-verbosity = Terse or verbose announcements
command-mod-sonification = Sonification on or off
command-mod-braille = Braille on or off
command-mod-braille-mode = Braille review line or sparkline
command-mod-visual = Visual highlight on or off
command-mod-reset = Reset the toggles to the profile's defaults
command-stream-connect = Connect to a live stream…
command-stream-listen = Listen live
command-stream-set-up = Set up live listening…
command-output-send = Send to other programs…
command-output-stop = Stop sending
# The palette's result count, announced as it filters; $count is a number.
command-results =
    { $count ->
        [one] { $count } command
       *[other] { $count } commands
    }
command-no-results = No commands match.
keyboard-reference-title = Keyboard shortcuts
keyboard-no-binding = No shortcut

## Help for the focused element (F1; KB-09, keyboard §5.17). Each place has a name and a text
## that says what it is for, in plain words and short sentences. $primary is Ctrl or Cmd.

# $place is one of the names below.
ui-help-title = Help: { $place }
ui-help-keys = Keys
ui-help-in-palette = In the command palette
# $keys is the shortcut of "Keyboard shortcuts here", such as Shift+F1.
ui-help-all-shortcuts = After you close this help, { $keys } lists all shortcuts here.
# When a screen reader keeps the arrow keys for reading (keyboard §2).
ui-help-reading-mode = If the arrow keys do not move through the chart, your screen reader is using them to read. In the chart explorer, use focus mode in NVDA or Orca or forms mode in JAWS, or turn off scan mode in Narrator or Quick Nav in VoiceOver.

ui-help-app = SONARITHM
ui-help-app-about = SONARITHM turns data into sound. The window has five regions: the top bar, Project, Workspace, Inspector and Status. The command palette lists everything you can do. The Tutorial tab of the Status region teaches how to hear a chart.
ui-help-top = Top bar
ui-help-top-about = The File menu opens, saves and exports your work. The transport beside it plays the sound.
ui-help-transport = Transport
ui-help-transport-about = These controls play, pause and stop the sound, move through it and set its speed. When there is nothing to play yet, Play says why.
ui-help-project = Project
ui-help-project-about = This is your project and the data that is open in it. Show puts a file in the workspace, and Close closes it. Data that cannot be found and work that was not saved are listed here too.
ui-help-workspace = Workspace
ui-help-workspace-about = The workspace shows your data in tabs. Plot has the chart explorer, Table has every value, and Spec has the text that says how the data sounds. Data read from a chart also has a Points tab.
ui-help-explorer = Chart explorer
ui-help-explorer-about = Here you move through the chart and hear each value. Left and right move along the data. Down goes into more detail, from the dataset to a series, a segment and a point, and up goes back out. The Ask menu answers questions about the series, such as its maximum.
ui-help-braille = Braille line
ui-help-braille-about = This line shows the place you are at in the chart, for a braille display. It is a review line or a small picture of the data. On the picture, a routing key goes to the point under it.
ui-help-plot = Plot
ui-help-plot-about = This is the chart as a picture. The buttons zoom in and out and move the part that is shown. To hear the values one by one, go to the chart explorer above the plot.
ui-help-table = Table
ui-help-table-about = The table has every row of the data. It loads 1,000 rows at a time and gets the next ones as you move. The row you are on is also your place in the chart explorer and in the plot.
ui-help-points = Points
ui-help-points-about = These are the points that were read from a chart, with how sure each value is. Choose a point in the table, then correct or delete it in the form below. You can also add points, and save the corrections to a file.
ui-help-spec = Spec editor
ui-help-spec-about = The spec is the text that says how the data sounds, in JSON. Your changes are heard after you apply them. Problems are counted above the editor and listed in the Diagnostics tab.
ui-help-inspector = Inspector
ui-help-inspector-about = The Inspector changes how the data sounds without editing the spec: what is mapped to pitch, its range, the pace and the mode. Each change can be undone.
ui-help-function = Function and speed-up
ui-help-function-about = For a function, this lists its critical points, such as zeros and extremes, and choosing one goes there. The audification calculator shows what happens when data is played directly as a waveform: its length and whether you can hear its frequencies.
ui-help-splitter = Region edge
ui-help-splitter-about = This edge sets the width of the region beside it. You can also collapse the region. A collapsed region has an Expand button.
ui-help-status = Status
ui-help-status-about = This region says where you are and what happened. Its tabs are Announcements, which keeps the latest things that were said, Diagnostics, which lists problems in the spec, Checks, which says what makes a sound hard to understand, Streams, which has the live streams, and Tutorial, which teaches how to hear a chart.
ui-help-announcements = Announcements
# $limit is how many are kept.
ui-help-announcements-about = The last { $limit } things that SONARITHM said are written here, the newest last, also while speech is off. Read them with your screen reader's reading keys.
ui-help-diagnostics = Diagnostics
ui-help-diagnostics-about = These are the errors, warnings and notes about the spec. Each one says what is wrong and where.
ui-help-checks = Checks
ui-help-checks-about = This tab compares the sound with design rules from research and says what can make it hard to understand. A finding says what is wrong. Its buttons explain the rule, turn it off, or fix it, and Undo takes each change back. Notes about default values are in the Diagnostics tab.
ui-help-streams = Streams
ui-help-streams-about = Each live stream you connected to is listed here. Listen live starts and ends its sound. Pause and Hide notices keep the connection, and Stop ends it.
ui-help-tutorial = Tutorial
ui-help-tutorial-about = The tutorial teaches how to hear a chart, step by step, in the real window. You can leave it at any time and go on later. No step has a time limit.
ui-help-dialog = Dialog
ui-help-dialog-about = A dialog is a small window over the app. The rest of the app waits until you close it. After this help is closed, you are back in the dialog.
ui-help-palette = Command palette
ui-help-palette-about = The palette lists every command with its shortcut. Type part of a name to find a command.

ui-help-key-arrows = Arrow keys
ui-help-key-left-right = Left and Right
ui-help-key-up-down = Up and Down
ui-help-key-right = Right
ui-help-key-left = Left
ui-help-key-home-end = Home and End
ui-help-key-page = Page Up and Page Down
ui-help-key-primary-home-end = { $primary }+Home and { $primary }+End
ui-help-key-enter = Enter
ui-help-key-enter-header = Enter on a column heading
ui-help-key-section = Enter or Space on a section heading
ui-help-key-braille-review = Arrow keys, Home and End
ui-help-key-tab = Tab
ui-help-key-escape = Escape
ui-help-grid-arrows = Move between cells
ui-help-grid-home-end = First or last cell of the row
ui-help-grid-page = Previous or next page of rows
ui-help-grid-ends = First or last cell of the whole table
ui-help-grid-sort = Sort by that column
ui-help-toolbar = Move between the buttons
ui-help-tabs = Previous or next tab, on the row of tabs
ui-help-list-move = Previous or next in the list
ui-help-braille-review = Read along the line
ui-help-braille-enter = On the picture, go to the point under the caret
ui-help-spec-tab = Leave the editor
ui-help-inspector-section = Open or close the section
ui-help-inspector-step = Change a number by one step
ui-help-inspector-page = Change a number by ten steps
ui-help-splitter-width = Move the edge; with Shift, in larger steps
ui-help-splitter-ends = Narrowest or widest
ui-help-splitter-enter = Collapse the region
ui-help-diagnostics-enter = Go to its place in the spec
ui-help-checks-buttons = Go to the finding's buttons
ui-help-checks-to-row = Go back to the finding
ui-help-dialog-tab = Next control
ui-help-dialog-escape = Close the dialog
ui-help-palette-enter = Run the command
ui-help-palette-escape = Clear the text, or close the palette when there is none

## Chart image calibration (C02-T10; 10 §3.1, §5; keyboard-and-navigation §5.11). A PNG or
## JPEG chart is read through anchors the user enters on each axis: a pixel and the value it
## stands for. $name is the image's file name, shown as it is.

command-chart-open-image = Open chart image…
command-view-points = Points
command-points-next-lowest = Next point of lowest confidence
ui-chart-image-open-title = Open chart image
ui-chart-image-path = Chart image file
ui-chart-image-path-hint = The full path of a PNG or JPEG chart image.
ui-chart-image-open = Open
ui-calibrate-title = Calibrate { $name }
# The image's text alternative. $x and $y are its width and height in pixels.
ui-calibrate-image = { $name }, a chart image of { $x } by { $y } pixels
ui-calibrate-crosshair-x = Crosshair x (pixels)
ui-calibrate-crosshair-y = Crosshair y (pixels)
# A crosshair position. $index is a pixel number; $value is the value there once the axis is
# calibrated: a number, a date or a category label.
ui-calibrate-pixel = Pixel { $index }
ui-calibrate-pixel-value = Pixel { $index }, value { $value }
ui-calibrate-pixel-x = Pixel x
ui-calibrate-pixel-y = Pixel y
ui-calibrate-axis-x = x axis
ui-calibrate-axis-y = y axis
# An axis's scale picker. $axisLabel is ui-calibrate-axis-x or ui-calibrate-axis-y.
ui-calibrate-scale-of = { $axisLabel } scale
ui-calibrate-axis = Axis of the new anchor
ui-calibrate-scale-linear = Linear
ui-calibrate-scale-log = Logarithmic
ui-calibrate-scale-date = Date
ui-calibrate-scale-category = Category
ui-calibrate-value = Value at the crosshair
ui-calibrate-value-number-hint = The axis value at the crosshair, as its tick label reads.
ui-calibrate-value-date-hint = A date at the crosshair, such as 2024-01-31.
ui-calibrate-value-category-hint = The category's label at the crosshair, as the chart shows it.
ui-calibrate-add = Add anchor at the crosshair
# One anchor. $label is its short name (x1, y2); $x and $y its pixel; $value as entered.
ui-calibrate-anchor = { $label }: pixel { $x }, { $y }, value { $value }
ui-calibrate-anchor-delete = Delete { $label }
ui-calibrate-anchors-none = No anchors yet. Add at least two.
ui-calibrate-anchor-added = { $label } added.
ui-calibrate-anchor-deleted = { $label } deleted.
ui-calibrate-checks = Checks
# How each axis stands. $axisLabel is ui-calibrate-axis-x or ui-calibrate-axis-y; $count is a
# number of anchors; $value is the fit's residual as a percentage of the axis.
ui-calibrate-axis-pending =
    { $count ->
        [one] { $axisLabel }: { $count } anchor, at least 2 needed
       *[other] { $axisLabel }: { $count } anchors, at least 2 needed
    }
ui-calibrate-axis-fits = { $axisLabel }: { $count } anchors fit within { $value }
ui-calibrate-apply = Read the chart
ui-calibrate-not-ready = Add at least two anchors on each axis, then read the chart.
# The area of the image that is read (#516).
ui-calibrate-area = Area to read
ui-calibrate-area-anchors = The anchors' area
ui-calibrate-area-detected = The plot area found from the axis lines
ui-calibrate-area-image = The whole image
ui-calibrate-area-hint = Place anchors on the outermost ticks: anything beyond them is not read.
ui-calibrate-area-none-hint = Place anchors on the outermost ticks: anything beyond them is not read. No plot area was found from the axis lines.
# A check or read whose image session has ended (SNR-APP-096).
ui-calibrate-session-ended = The image is no longer open. Cancel, then open the image again.
# A read that finished after Cancel: its dataset is closed again (C01-T13).
ui-calibrate-read-cancelled = Read cancelled: { $name } was not opened.

## The spec editor (B05-T03; keyboard-and-navigation §5.9, §5.10). Diagnostics are said with
## their severity, place, code and message; $detail is the code and the app core's message.

ui-spec-editor = Spec (JSON)
ui-spec-loading = Loading the spec editor.
ui-spec-empty-hint = No spec yet. Choose what to hear to make one, or type one here and apply it with { $key }.
# The editor's description: a summary of the live diagnostics, read when the editor is focused.
ui-spec-summary =
    { $errors ->
        [0] { $warnings ->
                [0] { $notes ->
                        [0] No problems.
                        [one] { $notes } note.
                       *[other] { $notes } notes.
                    }
                [one] { $warnings } warning, { $notes } notes.
               *[other] { $warnings } warnings, { $notes } notes.
            }
        [one] { $errors } error, { $warnings } warnings, { $notes } notes.
       *[other] { $errors } errors, { $warnings } warnings, { $notes } notes.
    }
ui-spec-checking = Checking the spec.
ui-severity-error = Error
ui-severity-warning = Warning
ui-severity-info = Note
# Where a diagnostic is; the whole spec when it has no place.
ui-diagnostic-location = Line { $line }, column { $column }
ui-diagnostic-location-none = Whole spec
# F8 and Enter on a diagnostic (keyboard §5.9, §5.10): $severity is one of the words above.
ui-spec-diagnostic = { $severity }, line { $line }, column { $column }. { $detail }
ui-spec-no-diagnostics = No problems in the spec.
# Apply (Primary+Enter): $count is the number of tracks, $duration the Score's length.
ui-spec-applied =
    { $warnings ->
        [0] Spec applied. Compiled { $count ->
                [one] { $count } track
               *[other] { $count } tracks
            }, { $duration }.
        [one] Spec applied. Compiled { $count ->
                [one] { $count } track
               *[other] { $count } tracks
            }, { $duration }, with { $warnings } warning.
       *[other] Spec applied. Compiled { $count ->
                [one] { $count } track
               *[other] { $count } tracks
            }, { $duration }, with { $warnings } warnings.
    }
ui-spec-applied-not-compiled =
    { $errors ->
        [one] Spec applied, not compiled: { $errors } error. First: { $detail }
       *[other] Spec applied, not compiled: { $errors } errors. First: { $detail }
    }
# A spec that plays a live stream; $on is whether one is listened to now.
ui-spec-applied-stream =
    { $on ->
        [yes] Spec applied. You will hear the change when you stop listening and start again.
       *[no] Spec applied. "Listen live" in the Streams tab plays it.
    }
# After the app core's message that the sound of an applied spec would last too long.
ui-spec-too-long = Use less data or a faster pace.
ui-spec-not-applied = Spec not applied: { $cause }
# Apply set the spec (Undo steps it back), but the compile could not run at all.
ui-spec-applied-compile-failed = Spec applied, but it could not be compiled: { $cause }
# A part of the app that loads on demand failed to load; $name is the part.
ui-chunk-failed = { $name } could not load: { $cause } Close SONARITHM and start it again to retry.
# Corrections made while a live stream is monitored: said once, politely.
ui-recompile-held = Corrections are kept and will be heard after live monitoring stops.
# The compile after a correction paused playback; may be followed by ui-recompile-warnings.
ui-recompile-paused = Playback paused to use the corrected values.
# The same two after another change that needs a compile: a file relinked, or a project saved
# to another folder, which its SoundFonts are read from.
ui-recompile-held-change = The change is kept and will be heard after live monitoring stops.
ui-recompile-paused-change = Playback paused to use the change.
# A chart's corrections changed (an edit, an undo or redo, an import), so the applied spec was
# compiled again with them. Said only for new warnings and failures; $detail and $cause are the
# first diagnostic's code and message.
ui-recompile-warnings =
    { $count ->
        [one] Compiled with the corrected chart: { $count } new warning. { $detail }
       *[other] Compiled with the corrected chart: { $count } new warnings. First: { $detail }
    }
ui-recompile-failed = The corrections are kept, but the spec could not be compiled with them. Playback and exports still have the old values. { $cause }
ui-recompile-failed-no-score = The corrections are kept, but the spec could not be compiled with them. There is nothing to play yet. { $cause }
ui-spec-format-failed = Cannot format the spec: it is not valid JSON. Fix the syntax error first.
ui-spec-formatted = Spec formatted.
ui-spec-no-completions = No completions here.
# The spec changed outside the editor (the inspector, undo) while the editor has unapplied edits.
ui-spec-changed-outside = The spec changed outside the editor. Your unapplied edits are kept.
ui-spec-load-current = Load the current spec
# Load the current spec replaces unapplied edits as one edit that undo brings back.
ui-spec-loaded-current = Loaded the current spec. Undo in the editor brings your edits back.
# A check whose request failed; the next change checks again.
ui-spec-check-failed = Could not check the spec. It is checked again at your next change.
# A command needs the spec editor, which could not load.
ui-spec-editor-unavailable = The spec editor is not available: it could not load. Close SONARITHM and start it again to retry.
# Preferences (B05-T03): whether completion opens while typing; off by default.
ui-spec-editor-section = Spec editor
ui-auto-complete = Show completions while typing
ui-auto-complete-note = When off, completions open only when you ask, with { $key }. A list that opens while typing can interrupt your screen reader.
# Undo and redo name which history they stepped (B05-T03): typing in the editor, or the spec.
ui-undo-text = Undid a text edit.
ui-redo-text = Redid a text edit.
ui-undo-spec = Undid spec change: { $label }
ui-redo-spec = Redid spec change: { $label }
# The one history also holds chart-point corrections (C02-T11); undoing one says so.
ui-undo-correction = Undid correction: { $label }
ui-redo-correction = Redid correction: { $label }
# Added when Undo or Redo takes away the spec of the live stream that is heard.
ui-history-live = The live sound goes on until you stop listening.
ui-nothing-to-undo = Nothing to undo.
ui-nothing-to-redo = Nothing to redo.
command-spec-edit = Edit the spec
command-spec-mode-analysis = Analysis mode
command-spec-mode-presentation = Presentation mode
command-spec-mode-monitoring = Monitoring mode
command-spec-apply = Apply the spec
command-spec-next-diagnostic = Go to the next diagnostic
command-spec-previous-diagnostic = Go to the previous diagnostic
command-spec-format = Format the spec
command-spec-complete = Show completions
command-spec-find = Find in the spec

## The inspector (B05-T02; keyboard-and-navigation §5.8, engine-identity §7). Section titles say
## what they hold first and the engine second. Values come with their unit and range.

ui-section-mapping = Mapping, NUMISONA
ui-section-concepts = Data concepts, NUMISONA
ui-section-cues = Context cues, AUDAXIS
ui-section-mode = Mode
ui-inspector-no-spec = No spec yet. Choose what to hear to make one.
ui-inspector-migrated = This spec is from an older version, so it is shown here without editing. Update it with `sonarithm spec migrate` to edit it here.
ui-inspector-track = Track
ui-inspector-mark = Mark
# Said when another mark was chosen and settings that it cannot take were removed with the same
# edit (F-324); $names lists them, such as Pitch, Pan.
ui-inspector-mark-removed = Removed, because the new mark does not take it: { $names }.
ui-inspector-audify-settings = Speed-up
ui-mark-tone = Tone
ui-mark-glide = Glide
ui-mark-grain = Grain
ui-mark-audify = Audification
ui-mark-sample = Sample
ui-mark-model = Model
ui-mark-auto = Automatic
ui-channel-pitch = Pitch
ui-channel-duration = Duration
ui-channel-taps = Taps
ui-channel-loudness = Loudness
ui-channel-pan = Pan
ui-channel-timbre = Timbre
ui-channel-brightness = Brightness
ui-channel-rate = Rate
ui-channel-density = Density
ui-inspector-field = Data field
ui-inspector-range = { $name } range
ui-inspector-range-low = { $name } range low
ui-inspector-range-high = { $name } range high
# A range's limits; $from and $to are values with their unit.
ui-inspector-range-limits = { $from } to { $to }.
ui-inspector-range-at-least = At least { $from }.
ui-inspector-range-at-most = At most { $to }.
ui-inspector-not-a-number = Not a number in { $unit }. Type a number, with or without its unit.
# The same for a range without a unit, and for the pace.
ui-inspector-not-a-number-plain = Not a number. Type a number, such as 0.5.
ui-inspector-pace-not-a-number = Not a number of points per second. Type a number, with or without its unit.
# A typed value outside the setting's limits, or not whole, was kept as this nearest value.
ui-inspector-adjusted = Set to { $value }, the nearest allowed value.
# A value that came from a default; $detail lists the design rules, such as SDR-08.
ui-inspector-default = Default ({ $detail }).
ui-inspector-default-plain = Default.
# A value that the spec leaves open and a profile fills in: the listener's own, or the project's.
ui-inspector-from-profile =
    { $by ->
        [project] From this project's profile.
       *[you] From your profile.
    }
ui-inspector-reset = Reset { $name } to default
ui-inspector-reset-done = Reset to default: { $name }.
# The name of an edit in the undo history; $name is the setting.
ui-edit-set = Set { $name }
ui-edit-reset = Reset { $name }
ui-inspector-refused = Not changed: { $cause }
ui-inspector-polarity = { $name } polarity
ui-polarity-auto = Automatic
ui-polarity-positive = Positive
ui-polarity-negative = Negative
ui-polarity-effect-positive = Polarity positive: higher values sound higher.
ui-polarity-effect-negative = Polarity negative: higher values sound lower.
ui-polarity-effect-auto-positive = Automatic, from the field's concept: higher values sound higher.
ui-polarity-effect-auto-negative = Automatic, from the field's concept: higher values sound lower.
ui-inspector-scale = { $name } scale
ui-scale-symlog = Symmetric logarithmic
ui-scale-sqrt = Square root
ui-scale-pow = Power
ui-scale-psychophysical = Psychophysical
ui-scale-quantile = Quantile
ui-scale-band = Band
ui-scale-ordinal = Ordinal
ui-inspector-space = Pitch space
ui-space-log-frequency = Logarithmic frequency (semitones)
ui-space-linear-frequency = Linear frequency (hertz)
ui-space-mel = Mel
ui-space-erb = ERB rate
ui-space-bark = Bark
ui-inspector-concept = Concept of { $name }
ui-concept-none = No concept
ui-concept-flagged = Listeners disagree about this concept's direction, or no study exists, so a compile warns.
ui-inspector-ticks = Ticks
ui-toggle-auto = Automatic
ui-toggle-on = On
ui-toggle-off = Off
ui-inspector-reference = Reference tone
ui-reference-none = None
ui-reference-dynamic-extreme = Running extreme
ui-reference-static-value = Fixed value
ui-reference-zero-line = Zero line
ui-inspector-pace = Pace
ui-inspector-pace-value =
    { $value ->
        [one] { $value } point per second
       *[other] { $value } points per second
    }
# The mode switch (B05-T06; SDR-36, sound-design §2): the Inspector's radio group, its
# effect text (the group's description), the Status region's line and the palette commands.
ui-mode-analysis = Analysis
ui-mode-presentation = Presentation
ui-mode-monitoring = Monitoring
ui-mode-effect =
    { $mode ->
        [presentation] Presentation: for an audience. Musical settings may change how values sound.
        [monitoring] Monitoring: for background awareness of live data.
       *[analysis] Analysis: pitch is continuous, for reading exact values.
    }
ui-status-mode =
    { $mode ->
        [presentation] Presentation mode
        [monitoring] Monitoring mode
       *[analysis] Analysis mode
    }
# Said when the spec left Presentation mode and its musical settings went with the same edit,
# because no other mode takes them (F-341).
ui-mode-music-removed =
    { $what ->
        [scale] The scale was removed, because only Presentation mode has one. Undo brings it back.
       *[settings] The musical settings were removed, because only Presentation mode has them. Undo brings them back.
    }
ui-mode-no-spec = There is no spec to set the mode of. Open a file, then choose what to hear.

## The section "Music, AXONOTE" of the inspector (C04-T09; SDR-10, SDR-29): the instrument of a
## track, and in Presentation mode the scale, with what it costs in words.

ui-section-music = Music, AXONOTE
ui-instrument = Instrument
# With more than one track; $track is the ID of the one that is chosen in Mapping.
ui-instrument-of = Instrument of { $track }
ui-instrument-hear = Hear this instrument
ui-instrument-about-mallet = A struck sound that fades within the note.
ui-instrument-about-clarinet-like = A dark, sustained sound.
ui-instrument-about-sine = A pure, soft tone.
ui-instrument-about-square = A bright, buzzing tone, for reading charts by ear.
ui-instrument-about-soft-pad = A dark sound that starts and ends slowly.
# After the text about an instrument whose sound rests on no study.
ui-instrument-proposal = A proposal that listeners have not tested yet.
ui-instrument-from-spec = A SoundFont that the spec names.
ui-instrument-unknown = SONARITHM does not know this instrument, so the mallet plays.
# Said when "Hear this instrument" plays nothing.
ui-instrument-silent =
    { $reason ->
        [playing] Pause first. An instrument is not played over other sound.
        [live] Stop listening live first. An instrument is not played over a stream.
        [sonification_off] Sonification is off, so nothing is played.
       *[no_output] The instrument cannot be played, because no sound output opened.
    }
ui-instrument-failed = The instrument cannot be played: { $cause }
# Where no scale can be chosen; $mode is the mode of the spec.
ui-music-only-presentation =
    { $mode ->
        [monitoring] Monitoring mode keeps pitch continuous. A scale is for Presentation mode.
       *[analysis] Analysis mode keeps pitch continuous, so that you can read exact values. A scale is for Presentation mode.
    }
ui-music-to-presentation = Change to Presentation mode
ui-music-scale = Scale
ui-music-scale-none = None: continuous pitch
ui-music-scale-none-note = Every value keeps its own pitch.
ui-music-scale-custom = Custom, from the spec
# A scale in the list; $pitches is how many different pitches it leaves in the track's range.
ui-music-scale-option =
    { $pitches ->
        [one] { $name }, { $pitches } pitch
       *[other] { $name }, { $pitches } pitches
    }
ui-music-scale-major = Major
ui-music-scale-minor = Minor
ui-music-scale-harmonic-minor = Harmonic minor
ui-music-scale-melodic-minor = Melodic minor
ui-music-scale-dorian = Dorian
ui-music-scale-phrygian = Phrygian
ui-music-scale-lydian = Lydian
ui-music-scale-mixolydian = Mixolydian
ui-music-scale-locrian = Locrian
ui-music-scale-major-pentatonic = Major pentatonic
ui-music-scale-minor-pentatonic = Minor pentatonic
ui-music-scale-blues = Blues
ui-music-scale-whole-tone = Whole tone
ui-music-scale-chromatic = Chromatic
# What the chosen scale costs: three sentences, one after another. $low and $high are the ends
# of the track's pitch range in hertz.
ui-music-cost =
    { $pitches ->
        [one] { $pitches } pitch between { $low } and { $high } hertz.
       *[other] { $pitches } different pitches between { $low } and { $high } hertz.
    }
ui-music-cost-same = Values can sound the same if they lie closer together than { $percent } percent of the range.
ui-music-cost-shift = Each pitch moves by up to { $cents } cents.
ui-music-cost-none = No pitch of this scale lies between { $low } and { $high } hertz, so nothing changes.
# The note a scale starts on, C to B.
ui-music-tonic = Starts on
# A black key; $sharp and $flat are the letters of the notes below and above it.
ui-music-tonic-black = { $sharp } sharp, { $flat } flat
ui-music-tuning =
    { $kind ->
        [custom] Tuning: custom, from the spec.
       *[equal] Tuning: twelve equal steps in an octave.
    }

## The output level in the Status region (F-239), and the answer of "Say whether sound goes
## out, and its level". It is what SONARITHM sends to the output device, not what is heard.

ui-level = Output level
# $value is a level with its unit; for [low] it is the meter's lowest.
ui-level-reading =
    { $state ->
        [stopped] Not playing
        [off] Sonification is off
        [waiting] Waiting for data
        [starting] Starting
        [none] No reading
        [no-data] No new data
        [silent] Silent
        [low] Below { $value }
       *[level] { $value }
    }
# Beside the reading while the limiter holds the output down, or did since the sound started.
ui-level-mark =
    { $state ->
        [now] Limiting
       *[earlier] Limited earlier
    }
# What a screen reader reads: the reading, then the mark.
ui-level-marked =
    { $state ->
        [now] { $value }, limiting
       *[earlier] { $value }, limited earlier
    }
ui-level-answer-sending =
    { $state ->
        [named] SONARITHM is sending sound to { $device }
       *[unnamed] SONARITHM is sending sound
    }, { $side ->
        [left] left side only, peak { $value }
        [right] right side only, peak { $value }
       *[both] peak { $value }
    }.
ui-level-answer-low = Playing, very quiet: below { $value }.
# $time is a number of seconds with its unit.
ui-level-answer-silent =
    { $state ->
        [live] Listening live, silent for { $time }.
       *[playing] Playing, but silent for { $time }.
    }
# $name is the name of the command that turns sonification on.
ui-level-answer =
    { $state ->
        [off] Playing, but sonification is off. "{ $name }" in the command palette turns it on.
        [waiting] Listening live, waiting for data.
        [starting] The sound is starting.
        [none] Playing, but the app gets no level from the output.
        [no-data] Listening live, no new data.
       *[stopped] Not playing.
    }
ui-level-answer-volume = The sonification volume is { $value }.
ui-level-answer-limited =
    { $state ->
        [now] The output is being limited. A lower sonification volume in Preferences avoids it.
       *[earlier] The output was limited earlier.
    }

## The export dialog (B05-T05; FR-100, FR-101; A11Y-17, A11Y-24). The result is said once,
## with its length, sample rate and loudness; progress is shown, never spoken step by step.

ui-export-title = Export audio
ui-export-format = Format
ui-export-wav = WAV, 24-bit
ui-export-flac = FLAC, 24-bit
ui-export-choose = Choose file…
# The file name the save dialog suggests when no dataset is open (no extension).
ui-export-default-name = sonification
ui-export-file = File: { $name }
ui-export-no-file = No file chosen yet. Choose where to save it first.
ui-export-sample-rate = Sample rate
ui-export-rate-spec = From the spec
ui-export-cues = Write the cue sidecar (WebVTT)
ui-export-cues-note = A text track of the speech and insight cues, with their times, for players and for reading.
ui-export-level = Keep the rendered level
ui-export-level-note = Off: the file is normalized to the loudness target. On: it keeps the level as rendered.
# After an export, Export runs again with the same file.
ui-export-start = Export
ui-export-cancel = Cancel export
ui-close = Close
# The progress bar's name; it shows once a file is chosen.
ui-export-progress = Export of { $name }
ui-export-not-started = Not started
# The alert dialog when the file exists and the save dialog did not ask about it (the
# extension was added after it): Cancel is the default.
ui-export-exists = { $name } already exists. Replace it?
ui-export-keep = Cancel
ui-export-replace = Replace
ui-export-started = Exporting { $name }.
# $duration is the length in words, $rate the sample rate with its unit, $loudness the
# integrated loudness with its unit or the word for silence.
ui-export-done = Exported { $name }: { $duration }, { $rate }, { $loudness }.
ui-export-done-cues = Cues in { $cues }.
# What the render warned about, after the result: the first is said and each one is shown.
# $message is a sentence of its own, with its full stop.
ui-export-warning = Warning: { $message }
# Said after the first warning. $count is how many there are besides it.
ui-export-more-warnings =
    { $count ->
        [one] { $count } more warning is listed in the dialog.
       *[other] { $count } more warnings are listed in the dialog.
    }
ui-export-silent = silent
ui-export-failed = Export failed: { $cause }
ui-export-refused = Export not started: { $cause }
ui-export-cancelled = Export cancelled.
ui-export-duration =
    { $minutes ->
        [0]
            { $seconds ->
                [one] { $seconds } second
               *[other] { $seconds } seconds
            }
        [one]
            { $seconds ->
                [one] { $minutes } minute { $seconds } second
               *[other] { $minutes } minute { $seconds } seconds
            }
       *[other]
            { $seconds ->
                [one] { $minutes } minutes { $seconds } second
               *[other] { $minutes } minutes { $seconds } seconds
            }
    }

## The correction view (C02-T11; keyboard-and-navigation §5.12)

ui-points-label = Points of { $name }
ui-points-loading = Loading points…
ui-points-none = This chart has no points.
ui-points-not-chart = This dataset was not read from a chart, so it has no points to correct.
ui-points-read-only = These points are read-only: open the chart file again to correct them.
ui-points-column-point = Point
ui-points-column-series = Series
ui-points-column-x = x
ui-points-column-y = Value
ui-points-column-lowest = Lowest confidence
ui-points-shown = { $shown } of { $total } points shown
# The overlay's text alternative; $name is the chart, $count the points marked on it.
ui-points-overlay = { $name }, with { $count } points marked
# A point's mark on the overlay: its ID and its value.
ui-points-mark = { $point }: { $value }
ui-points-selected = Selected point
ui-points-none-selected = Select a point in the table.
# The selected point was deleted or undone elsewhere; $point is its ID, such as "+e1".
ui-points-gone = { $point } is no longer in the chart. Select a point in the table.
ui-points-new-value = New value
ui-points-correct = Correct value
ui-points-delete = Delete point
ui-points-add-heading = Add a point
ui-points-add-series = Series
ui-points-add-x = x
ui-points-add-x-hint = A number, a category label or a date, as the chart's x axis shows it.
ui-points-add-y = Value
ui-points-add = Add point
# Said after a correction, from the new reading; $point is the ID, $value its value.
ui-points-edited = { $point }: { $value }, edited
ui-points-deleted = { $point } deleted.
ui-points-added = Point added to { $series }.
# Said when the edit just made did not apply (SNR-ENG-386).
ui-points-not-applied = The correction to { $point } was not applied: the point no longer has the value it was made on.
ui-points-no-lowest = No point has a lowest-confidence stretch.
ui-points-file-heading = Correction file
ui-points-export-path = Export to
ui-points-export-path-hint = The full path of a .json file, in a folder that exists.
ui-points-export-notes = Include notes
ui-points-export-image = Include the image (PNG only)
ui-points-export = Export
ui-points-exported = Corrections exported to { $name }.
ui-points-import-path = Import from
ui-points-import-path-hint = The full path of a correction file.
ui-points-preview = Preview
ui-points-import = Import
# What an import would do; each count may be 0.
ui-points-preview-summary =
    { $applies ->
        [one] One edit applies
       *[other] { $applies } edits apply
    }; { $conflicts ->
        [one] one conflicts with an edit here
       *[other] { $conflicts } conflict with edits here
    }; { $duplicates ->
        [one] one is here already
       *[other] { $duplicates } are here already
    }.
ui-points-imported =
    { $applies ->
        [one] One edit imported.
       *[other] { $applies } edits imported.
    }
ui-points-load-failed = The points could not be loaded.
# After a delete, the next point takes the focus; $point is the deleted one, $next the next.
ui-points-deleted-next = { $point } deleted. { $next } selected.
# Names of corrections in the undo history.
ui-points-undo-move = Correct { $point } to { $value }
ui-points-undo-delete = Delete { $point }
ui-points-undo-add = Add a point to { $series }
## Live streams (B06-T06; A11Y-16, ADR-0012). $transport is websocket, osc, serial, mqtt
## or tail; $target is what the app core names (a URL, a port, or a file name alone).

ui-stream-connect = Connect to a live stream
ui-stream-transport = Source
ui-stream-transport-name =
    { $transport ->
        [websocket] WebSocket
        [osc] OSC over UDP
        [serial] Serial port
        [mqtt] MQTT
       *[tail] A file that grows
    }
ui-stream-url = Address
ui-stream-url-note = For example ws://localhost:8080 or mqtt://broker:1883.
ui-stream-port = Port
ui-stream-port-note = A UDP port number for OSC, or a device such as COM3 or /dev/ttyUSB0 for serial.
ui-stream-topic = Topic
ui-stream-path = File to follow
ui-stream-path-note = The full path of a file that grows, such as a log. Only new lines are played. The start of the file is read too, to find its column names.
ui-stream-required = Fill this in to continue.
ui-stream-continue = Continue
# The consent prompt (ADR-0012): nothing opens until the listener chooses Connect.
ui-stream-consent-title = Connect to this source?
ui-stream-consent =
    SONARITHM will open { $transport ->
        [websocket] a WebSocket connection to
        [osc] OSC over UDP, listening on every network interface, on port
        [serial] the serial port
        [mqtt] an MQTT subscription at
       *[tail] the file
    } { $target }. It only receives data: nothing is sent from this computer. You can pause, hide or stop it in the Streams tab.
# A file on another computer (\\host\share\…): reading it contacts that host.
ui-stream-consent-network = SONARITHM will read the file { $target } from another computer, { $host }, over the network, and Windows may sign in to { $host } as you to do so. Only choose Connect if you trust { $host }. You can pause, hide or stop it in the Streams tab.
ui-stream-consent-topic = Topic: { $topic }.
ui-stream-connect-action = Connect
ui-streams-empty = No live stream is open. Connect one with "Connect to a live stream…" in the command palette.
# A stream of a broker: its address and topic.
ui-stream-name = { $target }, topic { $topic }
# One stream in the Streams tab, below its name. First whether it is the one heard.
ui-stream-listening =
    { $state ->
        [waiting] Listening live, waiting for data.
        [paused] Listening live, paused.
       *[playing] Listening live.
    }
# No row has come for a while, although it is connected (`StreamInfo.quiet`).
ui-stream-quiet = No new data.
ui-stream-status =
    { $connection ->
        [connecting] Connecting
        [connected] Receiving
        [paused] Paused, data discarded
        [reconnecting] Lost, trying again
       *[stopped] Stopped
    }, notices { $notices ->
        [active] spoken
        [paused] waiting
       *[hidden] logged only
    }. { $received } received, { $invalid } dropped.
# Beside the stream that is heard, about its sound: $detail is the app core's code and message.
ui-stream-notice = Notice: { $detail }
ui-stream-listen = Listen live
# The description of "Listen live" while the project's spec does not play that stream.
ui-stream-listen-setup = Asks what to hear first.
ui-stream-pause = Pause
ui-stream-hide = Hide notices
ui-stream-stop = Stop
# Said when a stream control fails; $detail is the app core's message.
ui-stream-control-failed =
    Could not { $action ->
        [pause] pause
        [resume] resume
        [hide] hide the notices of
        [show] show the notices of
        [listen] listen to
        [stop-listening] stop listening to
       *[stop] stop
    } { $target }. { $detail }

## Sending the notes to other programs (C04-T09; ADR-0012, ADR-0017 "Live output"). $kind is midi
## or osc. $target, a port's name or an address, is shown in the dialog and never said elsewhere.

ui-output-title = Send to other programs
ui-output-about = While your sound plays, its notes can also go to another program, such as a synthesizer. Nothing is sent before you start it here, and nothing is kept for the next time.
ui-output-volume = The volume in SONARITHM does not reach the other program. Turn that one down first. It goes on getting the notes when sonification is off here.
ui-output-midi = MIDI
ui-output-port = MIDI port of this computer
ui-output-port-note = Some ports belong to a network driver and pass the notes on to other computers. SONARITHM cannot tell which.
ui-output-no-ports = No MIDI port was found. Connect a device, or start a program that makes a port, then look again.
ui-output-look = Look for ports again
ui-output-start-midi = Start sending MIDI
ui-output-osc = OSC
ui-output-address = Address and port
ui-output-address-note = An IP address and a port, for example 127.0.0.1:57120 for this computer.
ui-output-continue = Continue
# The question before anything is opened (ADR-0012).
ui-output-question-title = Send the notes there?
ui-output-question =
    { $where ->
        [network] SONARITHM will send every note over the network to { $target } while the sound plays. Whoever receives them can work out your data from the pitches. Nothing is sent before you start.
       *[here] SONARITHM will send every note to { $target }, on this computer, while the sound plays. Nothing is sent before you start.
    }
# After the question while there is no sound: the consent is for the data of the next one.
ui-output-question-silent = Nothing plays yet. The next sound you make is sent there.
ui-output-start = Start sending
ui-output-started =
    { $kind ->
        [osc] OSC output started.
       *[midi] MIDI output started.
    }
ui-output-sending-to = Sending to { $target }.
ui-output-stop-one =
    { $kind ->
        [osc] Stop sending OSC
       *[midi] Stop sending MIDI
    }
# In the Status region while an output is open: what is sent, not where to.
ui-output-sending =
    { $kind ->
        [osc] { $where ->
            [network] Sending notes as OSC over the network.
           *[here] Sending notes as OSC on this computer.
        }
       *[midi] Sending notes as MIDI.
    }
ui-output-not-live = Not while you listen live.
ui-output-stop = Stop sending
# Said after "Stop sending"; $what is all when every output ended.
ui-output-stopped =
    { $what ->
        [midi] MIDI output stopped.
        [osc] OSC output stopped.
       *[all] Nothing is sent to other programs any more.
    }
ui-output-stop-failed = Sending did not stop: { $cause }
ui-output-none = Nothing is being sent to other programs.

## Setting up "Listen live" (ADR-0017). $name is the stream, $field the value to hear and $x
## the time field; both are data.

ui-listen-title = Listen to { $name }
ui-listen-which = Set up which stream?
ui-listen-waiting = Waiting for data from { $name }. A few seconds of it show what can be heard.
# Said once when the choices appear, while the focus stays on Cancel.
ui-listen-arrived = The first data has come. You can choose what to hear now.
ui-listen-no-numbers = Nothing from { $name } can be heard: it has no field with numbers.
# A project that plays a stream was opened again, and the stream has another address now.
ui-listen-sound = Sound
ui-listen-keep = Keep this project's sound settings
ui-listen-keep-note = Only the stream they are used for changes.
ui-listen-choose = Choose again
ui-listen-choose-note = From the data that comes from this stream.
ui-listen-value = Value to hear
ui-listen-time = Time
ui-listen-time-hint = A field that counts seconds, or the moment each value arrives.
ui-listen-as-it-arrives = As it arrives
# How the value is heard (SDR-38).
ui-listen-mark = Heard as
ui-listen-mark-tone = Single notes
ui-listen-mark-tone-note = One note for each value.
ui-listen-mark-glide = One continuous sound
ui-listen-mark-glide-note = The pitch slides from value to value.
ui-listen-low = Lowest value
ui-listen-high = Highest value
ui-listen-range-hint = Values outside this range sound at its nearest end.
ui-listen-range-wrong = The lowest value must be below the highest.
ui-listen-events = Chime for unusual values
ui-listen-events-hint = A short sound marks a value that is far from the others.
# What Listen live will do, read with it.
ui-listen-plays = Plays { $field } along { $x }.
ui-listen-plays-arriving = Plays { $field } as it arrives.
# Added when values that have come are outside the chosen range, $low to $high, as when the
# suggestion leaves out a lone spike. $from and $to are the lowest and highest value that came.
ui-listen-outside = You will hear the range { $low } to { $high }. The data so far goes from { $from } to { $to }, and values outside the range sound at its nearest end.
ui-listen-replaces = This replaces the project's spec; Undo brings the old spec back.
ui-listen-saves = The project saves the stream's name and address, without any password. The data that comes is not saved.

# Above the plot, the table and the points while a live stream is heard.
ui-live-other-data = This is { $name }, not the live stream.
# Said once, when the spec is changed while a live stream is heard.
ui-live-edit = You will hear changes to the sound when you stop listening and start again.
ui-live-not-shown = The live stream's data is not shown here.

## Opening a data or chart file (C01-T13; keyboard-and-navigation §5.13). Only file names
## are shown or said, never paths.

ui-open-title = Open a project, data or chart file
ui-open-path = File
ui-open-path-hint = The full path of a project (.sonarithm), a data file (CSV, TSV, JSON, Parquet, Arrow, XLSX, ODS) or a chart file (SVG, PDF, HTML, PPTX, DOCX, or chart JSON).
ui-open-choose = Choose…
ui-open-open = Open
ui-open-filter-all = Projects, data and charts
ui-open-filter-data = Data files
ui-open-filter-chart = Chart files
ui-open-filter-project = SONARITHM projects
ui-open-image-refused = Open chart images with "Open chart image…": they need a calibration first.
# $name is the file that opened from a drop of several files.
ui-open-one-at-a-time = Only one file opens at a time: { $name } is opening.
# A data file opened; a chart says its extraction summary instead.
ui-open-opened =
    { $rows ->
        [one] { $name } opened: one row.
       *[other] { $name } opened: { $rows } rows.
    }
# Said once after opening data or a function that has no spec of its own.
ui-open-next-step = To hear it, use "Choose what to hear" in the File menu.
ui-open-template-failed = { $name } opened, but its chart spec could not be applied. The Spec tab shows why.

## Choose what to hear: a first sound for a data file or a function (11 §1). $field is the
## field to hear, $x the one to play it along, $name the dataset's name; fields are data.

ui-quick-title = Choose what to hear
ui-quick-value = Value
ui-quick-value-hint = Its numbers become the pitch.
ui-quick-along = X axis
ui-quick-along-hint = The sound moves along this field, as a line chart does from left to right.
# A field with its unit, as an option.
ui-quick-field-unit = { $field } ({ $unit })
# What the button will do, read with it. $replaces is whether the project has a spec already.
ui-quick-summary =
    { $replaces ->
        [yes] Plays { $field } along { $x }, from { $name }. This replaces the project's spec; Undo brings the old spec back.
       *[no] Plays { $field } along { $x }, from { $name }.
    }
# After the summary, when the spec that is replaced has another mode: $mode is that mode.
ui-quick-mode =
    { $mode ->
        [presentation] This also changes the mode from Presentation to Analysis.
       *[monitoring] This also changes the mode from Monitoring to Analysis.
    }
# Added to it while a live stream is heard.
ui-quick-ends-listening = You will stop hearing the live stream.
ui-quick-make = Make the sound
# $duration is the sound's length.
ui-quick-ready =
    { $warnings ->
        [0] Ready to play: { $field }, { $duration }.
        [one] Ready to play: { $field }, { $duration }, with { $warnings } warning.
       *[other] Ready to play: { $field }, { $duration }, with { $warnings } warnings.
    }
# In the dialog, which stays open: $cause is the app core's sentence, and $restored whether
# the project still has the spec it had.
ui-quick-failed =
    { $restored ->
        [yes] The sound could not be made, and nothing was changed. { $cause }
       *[no] The sound could not be made. { $cause }
    }
# The same when a live stream was heard: the try has ended that.
ui-quick-failed-ended =
    { $restored ->
        [yes] The sound could not be made, and you no longer hear the live stream. The spec was not changed. { $cause }
       *[no] The sound could not be made, and you no longer hear the live stream. { $cause }
    }
# After $cause, when the sound would last too long: what can be done from here. $audify is
# whether the data can be audified, and $duration how long $field then lasts.
ui-quick-too-long =
    { $audify ->
        [yes] Open a file with fewer rows, or hear { $field } as an audification of { $duration }: the audification calculator in the Inspector makes one.
       *[no] Open a file with fewer rows.
    }
ui-quick-no-data = No data is open yet. Open a data file or make a new function first.
ui-quick-no-numbers = Nothing in { $name } can be heard: it has no field with numbers.
ui-quick-one-field = Only { $field } in { $name } holds numbers. A second field with numbers or dates is needed to play it along.

## Projects (B05-T09; ADR-0017, RFC-0002, RFC-0008). $name is a project's name or a file's
## name, never a path.

# The File menu, first in the top bar.
ui-file-menu = File
ui-file-recent = Open recent
ui-file-recent-none = No recent projects
ui-file-recent-title = Open a recent project
# Two recent projects share a file name, so each says which it is.
ui-file-recent-same = { $name }, { $index } of { $total }

ui-project-untitled = Untitled project
ui-project-unsaved = Unsaved changes
ui-project-saved = Saved
# A new project that nothing has changed: there is nothing to save yet.
ui-project-unchanged = No changes yet
ui-project-window-title = { $name } - SONARITHM
ui-project-window-title-unsaved = { $name }, unsaved changes - SONARITHM

ui-project-new-done = New project
ui-project-opened = { $name } opened.
ui-project-opened-unavailable =
    { $count ->
        [one] { $name } opened. One linked data file is unavailable.
       *[other] { $name } opened. { $count } linked data files are unavailable.
    }
# Added when the project plays the live stream $name. $state is whether it is connected; a
# file is saved by its name alone.
ui-project-plays-stream =
    { $state ->
        [connected] It plays the live stream { $name }. "Listen live" in the Streams tab starts it.
        [file] It plays the live stream { $name }. To hear it, use "Connect to a live stream…" in the command palette and give the file's full path again.
       *[closed] It plays the live stream { $name }. To hear it, use "Connect to a live stream…" in the command palette.
    }
# The project's diagnostics are listed in the Project region.
ui-project-opened-notes = The Project region has notes about it.
ui-project-save-done = { $name } saved.
ui-project-save-done-draft = { $name } saved, without the edits in the Spec tab that are not applied.
# Said after "saved" for data that is new in the file, when no question named it before.
ui-project-save-included = It now includes the data of: { $names }.
ui-project-save-linked = It now links to: { $names }.
ui-project-failed = The project was not saved. { $cause }
ui-project-open-failed = The project was not opened. { $cause }
# The window was asked to close while a dialog waits for an answer.
ui-project-answer-first = The window stays open until you answer this dialog.
# The project opened, but its spec did not compile, so there is nothing to play. $detail is
# the first error.
ui-project-not-compiled = The project's spec could not be compiled. { $detail }
ui-project-no-spec = This project has no spec yet, so it cannot be saved. "Choose what to hear" in the File menu makes one.

# Save as: what happens to the data, in plain words.
ui-project-save-as-title = Save the project as
ui-project-data = Data in the project
ui-project-embed = Include the data
# What each choice does. $names lists data by file name: "a.csv, b.csv" (F-300).
ui-project-embed-note = Includes the data of: { $names }. Anyone you give the file to can read it.
# Linked data that could not be verified is never copied (RFC-0002 §4).
ui-project-embed-missing = Unavailable, so only linked: { $names }.
ui-project-link = Link to the data files
ui-project-link-note = Links to: { $names }. The project keeps only where the files are, starting from its own folder, so it can hold folder names. It needs those files to stay where they are, unchanged. Anyone you give it to needs them too.
# Data with no known file, such as a function or data kept in the project itself.
ui-project-link-always = Included all the same, because there is no file to link to: { $names }.
# Data a save would include or link although the spec plays none of it.
ui-project-unused = The spec does not use: { $names }.
ui-project-leave-out = To leave out data that the spec does not use, close it. Your files stay as they are.
# In Save as and the unsaved-changes question, when the project plays the live stream $name.
ui-project-stream = Data from the live stream { $name } is not saved, only where it comes from.
# Save met data that was never saved with this project.
ui-project-data-title = Include the new data in { $name }?
ui-project-data-none = There is no new data any more. Save changes the rest of the project.
ui-project-data-body = The project has data that has not been saved with it before. Your choice is used for this save and the next ones. Data already saved stays as it is.
ui-project-path = File
ui-project-path-hint = The full path of the project file. It ends in .sonarithm.
ui-project-choose = Choose where to save…
ui-project-save = Save
ui-project-exists = { $name } already exists. Replace it?
ui-project-replace = Replace

# The unsaved-changes question. Cancel is the default and changes nothing.
ui-project-ask-title = Save the changes to { $name }?
ui-project-ask-body = If you don't save, the changes are lost.
ui-project-ask-draft = The Spec tab also has edits that are not applied. Saving does not include them, so they are lost either way.
ui-project-ask-draft-only = The Spec tab has edits that are not applied. They are lost if you go on.
ui-project-ask-draft-title = Discard the edits in the Spec tab?
ui-project-ask-no-spec-title = Discard the changes to { $name }?
ui-project-dont-save = Don't save
ui-project-discard = Discard

# The Project region (B05-T09). $name is a data file's name.
ui-project-unavailable = Unavailable data
ui-project-relink = Check and relink this file
ui-project-notes = Notes

# The open data (F-300). $name is a file's name, never a path.
ui-data-title = Open data
# Two open files share a name, so each says which it is, in the order they were opened.
ui-data-same = { $name } ({ $index } of { $total })
# $current is whether the Plot and Table tabs show it.
ui-data-rows =
    { $current ->
        [yes] { $rows ->
            [one] One row. Shown now.
           *[other] { $rows } rows. Shown now.
        }
       *[no] { $rows ->
            [one] One row.
           *[other] { $rows } rows.
        }
    }
ui-data-show = Show
ui-data-show-name = Show { $name }
ui-data-close = Close
ui-data-close-name = Close { $name }
ui-data-closed = { $name } closed.
ui-data-closed-shows = { $name } closed. { $other } is shown now.
# The question before a close that loses something: one sentence for each thing lost.
ui-data-close-title = Close { $name }?
ui-data-loss-spec = The spec plays this data. It cannot make the sound again without it.
ui-data-loss-corrections =
    { $count ->
        [one] Its correction is lost.
       *[other] Its { $count } corrections are lost.
    }
ui-data-loss-calibration = Its calibration is lost.
ui-data-loss-only-copy = SONARITHM knows no file to open it from again.
# $saved is whether the project's file holds the data.
ui-data-close-final =
    { $saved ->
        [yes] Undo does not bring it back. The project file keeps it until you save.
       *[no] Undo does not bring it back.
    }

# Checking a linked file the project could not verify (RFC-0008 §6, ADR-0017). $rows is the
# file's row count now, $total the one the project recorded.
ui-relink-title = Relink { $name }?
ui-relink-older = This data could not be verified against the project: the project has no record of the file's contents to compare it with.
ui-relink-changed = This file has changed since the project was saved.
ui-relink-read-differently = This file has not changed since the project was saved, but this version of SONARITHM reads it differently.
ui-relink-unchanged = This file is back, and it has not changed since the project was saved.
ui-relink-rows = It has { $rows } rows now; the project recorded { $total }.
ui-relink-rows-same =
    { $rows ->
        [one] It has { $rows } row.
       *[other] It has { $rows } rows.
    }
ui-relink-rows-differ = The number of rows has changed.
ui-relink-effect = If you relink it, SONARITHM uses the file as it is now. Relinking changes the project: save it to keep the link, or close it without saving to undo.
ui-relink-effect-unchanged = If you relink it, SONARITHM uses the file again. Save the project to keep the link, or close it without saving to undo.
ui-relink-relink = Relink
ui-relink-none = No linked data is unavailable.
ui-relink-choose = Check and relink linked data

# Work left by sessions that did not close properly: $count is how many.
ui-recovery-title = Recovered work
ui-recovery-announce =
    { $count ->
        [one] SONARITHM did not close properly last time. The Project region offers the work it had not saved.
       *[other] SONARITHM did not close properly { $count } times. The Project region offers the work it had not saved.
    }
ui-recovery-offer = SONARITHM did not close properly. The last changes may be missing from this work.
ui-recovery-recover = Recover the work from { $time }
ui-recovery-discard =
    { $count ->
        [one] Discard the recovered work…
       *[other] Discard all recovered work…
    }
ui-recovery-discard-title = Discard the recovered work?
ui-recovery-discard-body =
    { $count ->
        [one] It is deleted and cannot be brought back.
       *[other] The work of { $count } sessions is deleted and cannot be brought back.
    }
ui-recovery-discard-now = Discard
ui-recovery-recovered = The work is recovered. Save it to keep it.
ui-recovery-discarded = The recovered work is deleted.
ui-recovery-failed = The work could not be recovered. { $cause }

## Profiles (B05-T10; ADR-0020, SDR-15, SDR-38, A11Y-12): the listener's own preferences.
## $name is a profile's name, which is data, and so is $field.

command-app-profiles = Profiles
ui-profiles = Profiles
ui-profiles-open = Profiles…
ui-profile = Profile
ui-profile-none = None
ui-profile-preset = { $name } (preset)
ui-profile-now = Profile: { $name }
ui-profile-now-none = No profile is in use.
ui-profile-presets-note = The presets are proposals. They will change once blind and low-vision people have tested them.
ui-profile-none-note = Without a profile, everything is as the project and your settings have it.
ui-profile-speech-off-hint = Turns speech off
ui-profile-speech-off-note = This profile turns speech off: SONARITHM then says problems only.
ui-profile-sets = What it sets
ui-profile-sets-nothing = It sets nothing yet.
ui-profile-line = { $setting }: { $value }
# A value that something above the profile overrides. $by is you, project or spec, and
# $actual is what holds.
ui-profile-line-overridden =
    { $setting }: { $value }. { $by ->
        [you] Not in effect: you chose { $actual } yourself.
        [project] Not in effect: this project sets { $actual }.
       *[spec] Not in effect: the project's spec sets its own.
    }
ui-profile-use-its-choices = Use the profile's choices
ui-profile-copy = Make my own copy
ui-profile-copy-name = { $name } (mine)
ui-profile-first-name = My profile
ui-profile-settings = Its settings
ui-profile-saved-at-once = Each change is saved at once.
ui-profile-name = Name
ui-profile-as-spec = As the spec has it
ui-profile-instrument = Instrument
ui-profile-instrument-mallet = Mallet
ui-profile-instrument-clarinet-like = Clarinet-like
ui-profile-instrument-sine = Sine
ui-profile-instrument-square = Square
ui-profile-instrument-soft-pad = Soft pad
ui-profile-marks = Marks
ui-profile-marks-note = For new sounds, where the spec leaves the choice.
ui-profile-marks-discrete = Single notes
ui-profile-marks-continuous = One continuous sound
ui-profile-range = Pitch range
ui-profile-range-own = My own pitch range
ui-profile-range-low = Lowest pitch
ui-profile-range-high = Highest pitch
ui-profile-range-value = { $low } to { $high }
ui-profile-rate = Rate
ui-profile-rate-own = My own rate
ui-profile-rate-field = Points per second
ui-profile-order-terse = Order in short announcements
ui-profile-order-verbose = Order in long announcements
ui-profile-order-usual = Use the usual order
ui-part-level = Level
ui-part-x = Position on the x axis
ui-part-tags = Markers, such as "maximum"
ui-part-provenance = Where the value comes from
ui-part-hint = Key hint
ui-profile-flipped = Always flipped
ui-profile-flipped-note = Higher values of every field with one of these names sound the other way round, in every project.
ui-profile-flipped-remove = No longer flip { $field }
ui-profile-unflipped = “{ $field }” is no longer flipped. Saved in “{ $name }”.
ui-profile-verbosity = Announcements
ui-profile-verbosity-terse = short
ui-profile-verbosity-verbose = long
ui-profile-sound = Sound
ui-profile-speech = Speech
ui-profile-braille = Braille
ui-profile-visual = Visual highlight
ui-profile-on = on
ui-profile-off = off
ui-profile-ticks = Tick marks
ui-profile-reference = Reference tone
ui-profile-legend = Spoken legend before playback
ui-profile-voice = Spoken by
ui-profile-voice-screenReader = the screen reader
ui-profile-voice-selfVoicing = SONARITHM's own voice
ui-profile-duck = During speech
ui-profile-duck-yes = the sound gets quieter
ui-profile-duck-no = the sound pauses
ui-profile-voice-rate = Speaking rate
ui-profile-voice-rate-value = { $count } words per minute
ui-profile-keys = Own keys
ui-profile-keys-value =
    { $count ->
        [one] for one command
       *[other] for { $count } commands
    }
ui-profile-concept = Values of the concept { $name }
ui-profile-concept-positive = higher values sound higher
ui-profile-concept-negative = higher values sound lower
# Said once for each change. $speech is off when speech goes off with it, on when it comes
# back, and same when it stays.
ui-profile-in-use =
    { $speech ->
        [off] “{ $name }” is in use. Speech off.
        [on] “{ $name }” is in use. Speech on.
       *[same] “{ $name }” is in use.
    }
ui-profile-out-of-use =
    { $speech ->
        [off] No profile is in use. Speech off.
        [on] No profile is in use. Speech on.
       *[same] No profile is in use.
    }
ui-profile-copied = “{ $name }” is made and in use. Change it as you like.
ui-profile-saved = { $setting }: { $value }. Saved in “{ $name }”.
ui-profile-renamed = The profile is now called “{ $name }”.
ui-profile-part-moved = { $setting } is now { $position } of { $count }. Saved in “{ $name }”.
# Import and export through the system's dialogs: $file is a file's name, never its folder.
ui-profile-files = SONARITHM profiles
ui-profile-import = Import…
ui-profile-export = Export…
ui-profile-import-title = Import a profile
ui-profile-export-title = Export “{ $name }”
ui-profile-imported = “{ $name }” is imported. Choose it under Profile to use it.
ui-profile-exported = “{ $name }” is exported to { $file }.
# The flip that a profile keeps (SDR-15), beside the Inspector's choice for one spec. It goes
# by the field's name alone, so the text always says "every field named". $sounds and $says
# are higher or lower: what higher values sound like, and what the spec asks for.
command-map-flip-polarity = Flip polarity of the current series
ui-flip = Always flip “{ $field }” for me
ui-flip-note = For every field named “{ $field }”, in every project. Kept in your profile.
ui-flip-project = This project flips “{ $field }”. This switch cannot turn that off.
ui-flip-effect =
    Higher values sound { $sounds ->
        [higher] higher
       *[lower] lower
    }. The spec says { $says ->
        [higher] higher
       *[lower] lower
    }, and { $by ->
        [project] this project flips
       *[you] your profile flips
    } “{ $field }”.
ui-flip-concept =
    Higher values sound { $sounds ->
        [higher] higher
       *[lower] lower
    }, as { $by ->
        [project] this project
       *[you] your profile
    } sets it for the field's concept.
ui-flip-on =
    “{ $field }” is flipped: higher values sound { $sounds ->
        [higher] higher
       *[lower] lower
    }. { $copied ->
        [yes] This is kept in the new profile “{ $name }”, which is now in use, for every field named “{ $field }”.
       *[no] Kept in “{ $name }” for every field named “{ $field }”.
    }
ui-flip-off = “{ $field }” is no longer flipped. Saved in “{ $name }”.
ui-flip-live = You are listening to a live stream. Stop listening, then flip.
ui-flip-which = More than one series plays. Move to one of them first, or use the switch in the Inspector.
ui-flip-nothing = There is no pitch to flip yet.
ui-profile-failed = Nothing was changed. { $cause }
ui-profile-unread = The profiles could not be read. { $cause }

## The Checks tab (C05-T11; keyboard §5.10): what the perceptual lint found, and what can be
## done about it. $rules is a design rule's ID and $track a track's; $kind says whether a rule
## is turned off for the "track" or for the whole "spec". $what is the name of a fix
## (checks.ftl).

ui-checks-findings = Findings
# $state is "ready" when there are none, and "loading" or "notCompiled" when nobody knows yet.
ui-checks-none =
    { $state ->
        [loading] Checking…
        [notCompiled] Nothing is checked yet.
       *[ready] No findings.
    }
ui-checks-no-spec = There is no spec to check yet.
ui-checks-failed = The findings could not be read: { $cause }
ui-checks-not-compiled = The spec is checked when it is compiled.
ui-checks-stale = The spec has changed since it was compiled. These findings are from before.
ui-checks-check-now = Check now
ui-checks-about-rule = About { $rules }
ui-checks-fix = Fix: { $what }
# While the app tries the fix on a copy of the spec, and when no single change settles it.
ui-checks-fix-state =
    { $state ->
        [none] No automatic fix.
       *[looking] Looking for a fix…
    }
# Said when it is done; what came of the compile follows.
ui-checks-fixed = Fixed: { $what }.
ui-checks-refused = Not changed: { $cause }

# The button, the dialog's title, the edit's name in Undo, and what is said when it is done.
ui-checks-turn-off =
    { $kind ->
        [track] Turn off { $rules } for track { $track }…
       *[spec] Turn off { $rules } for this spec…
    }
ui-checks-turn-off-title =
    { $kind ->
        [track] Turn off { $rules } for track { $track }
       *[spec] Turn off { $rules } for this spec
    }
ui-checks-turn-off-edit =
    { $kind ->
        [track] Turn off { $rules } for track { $track }
       *[spec] Turn off { $rules } for this spec
    }
ui-checks-turned-off =
    { $kind ->
        [track] { $rules } is off for track { $track }.
       *[spec] { $rules } is off for this spec.
    }
ui-checks-reason = Reason
ui-checks-reason-about = The reason is written into the spec. Whoever gets the spec or the project can read it.
# Follows the sentence before it, only for a spec of version 0.1, which has no lint settings.
ui-checks-raises-version = This also raises the spec to version 0.2.
ui-checks-reason-missing = Say why, in a few words.
ui-checks-turn-off-action = Turn off

ui-checks-experimental = Experimental rules
ui-checks-experimental-about = They are inferences and were not tested with listeners.
ui-checks-experimental-set =
    { $on ->
        [yes] Experimental rules are on.
       *[no] Experimental rules are off.
    }

ui-checks-rule-title = Design rule { $rules }
# $kind is how binding the rule is, as the project's list of rules has it.
ui-checks-rule-strength =
    { $kind ->
        [MUST] Strength: must. A standard, or strong evidence from several studies.
        [SHOULD] Strength: should. Evidence from studies.
        [DEFAULT] Strength: default. A starting value that you can change.
        [RETIRED] This rule is retired.
       *[INFER] Strength: inference. It was not tested with listeners.
    }
ui-checks-rule-evidence = Based on:
