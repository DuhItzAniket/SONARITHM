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
ui-table-yes = yes
ui-table-no = no
# Said after a sort; $field is the column header.
ui-table-sorted-ascending = Sorted by { $field }, ascending
ui-table-sorted-descending = Sorted by { $field }, descending
ui-go-to-row = Go to row
ui-go-to-row-number = Row number
ui-go-to-row-action = Go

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
ui-explorer-hint = Arrow keys move through the chart. Press H for its keys.
ui-explorer-start = At the dataset
ui-explorer-go-to = Go to an x value
ui-explorer-go-to-value = X value
ui-explorer-go-to-action = Go
ui-explorer-find = Find a value
ui-explorer-find-value = Value
ui-explorer-find-action = Find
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
ui-tab-streams = Streams
ui-no-announcements = No announcements yet.
ui-no-diagnostics = No diagnostics.
ui-inspector-empty = Nothing is selected.

## Preferences (B01-T08). The volume note says in words what the slider does not do.

ui-preferences = Preferences
ui-audio = Audio
ui-output-device = Output device
ui-system-default-device = System default
ui-sonification-volume = Sonification volume
ui-volume-note = Sets the level of SONARITHM's sound only; the system volume does not change.
# ADR-0016, B04-T04: a latency measured for the selected device, used for the playhead.
ui-output-latency = Measured output latency
ui-output-latency-note = For the selected device, from a loopback or cable test. The playhead uses it instead of the system's estimate; leave it empty to use the estimate.
ui-display = Display
ui-gpu-high-performance = Use the high-performance GPU for plots
ui-gpu-restart-hint = Takes effect after a restart.
ui-gpu-unavailable = Only Windows lets SONARITHM choose the GPU; this system makes its own choice.
# Said and shown at start-up when the GPU setting could not be applied (B04-T02).
ui-gpu-fallback = The high-performance GPU setting will apply after SONARITHM is fully closed and started again.

## Commands (B02-T07; keyboard-and-navigation §5). Names say what the command does.

command-app-palette = Show the command palette
command-file-new = New project
command-file-open = Open a project or data file
command-file-save = Save the project
command-file-save-as = Save the project as
command-file-export = Export audio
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
command-transport-play-pause = Play or pause
command-transport-stop = Stop
command-transport-loop = Loop on or off
command-transport-back = Back 5 seconds
command-transport-forward = Forward 5 seconds
command-transport-go-to-time = Go to a time…
command-transport-stop-all = Stop all audio
command-view-next-region = Next region
command-view-prev-region = Previous region
command-view-menu-bar = Go to the menu bar
command-view-context-menu = Context menu
command-view-toggle-region = Collapse or expand this region
command-table-go-to-row = Go to row…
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
command-help-explorer = Explorer keys
command-mod-speech = Speech on or off
command-mod-verbosity = Terse or verbose announcements
command-mod-sonification = Sonification on or off
command-mod-braille = Braille on or off
command-mod-braille-mode = Braille review line or sparkline
command-mod-visual = Visual highlight on or off
command-mod-reset = Reset the toggles to the profile's defaults
command-stream-connect = Connect to a live stream…
# The palette's result count, announced as it filters; $count is a number.
command-results =
    { $count ->
        [one] { $count } command
       *[other] { $count } commands
    }
command-no-results = No commands match.
keyboard-reference-title = Keyboard shortcuts
keyboard-no-binding = No shortcut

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
ui-stream-path-note = The full path of a file that grows, such as a log. Only new lines are read.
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
# One stream in the Streams tab, by its target and transport.
ui-stream-status =
    { $target }: { $connection ->
        [connecting] connecting
        [connected] receiving
        [paused] paused, data discarded
        [reconnecting] lost, trying again
       *[stopped] stopped
    }, notices { $notices ->
        [active] spoken
        [paused] waiting
       *[hidden] logged only
    }. { $received } received, { $invalid } dropped.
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
       *[stop] stop
    } { $target }. { $detail }
