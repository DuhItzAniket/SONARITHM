# SPDX-FileCopyrightText: 2026 SONARITHM contributors
# SPDX-License-Identifier: MIT OR Apache-2.0

### The tutorial (B07-T01; docs/decisions/0017-ipc-protocol-v1.md, "The tutorial"). Texts that
### are said have at most two short sentences for each step and end with the key to press. The
### full text stays in the Tutorial tab. $key, $play and $stop are the person's own keys, or
### empty when a command has none: then the command palette is named. Nothing here says how
### long the tutorial takes, and nothing grades the person.

## The data and the project.

# The name of the tutorial's data. It says that the numbers are not measured.
tutorial-data-year = Made-up temperatures
# The project's name while it holds the tutorial, in place of "Untitled project".
tutorial-project = Tutorial
# Said once when an edit makes the tutorial's project the person's own.
tutorial-own = This is now a project of your own, with the tutorial's data in it. Save it to keep it.

## The offer in the Project region, and the Tutorial tab.

tutorial-title = Tutorial
tutorial-offer = Learn to hear a chart, in { $total } steps. You can stop and go on later.
tutorial-start = Start the tutorial
tutorial-continue = Continue the tutorial, step { $step } of { $total }
tutorial-no-offer = Do not offer again
tutorial-idle = The tutorial teaches how to hear a chart, in { $total } steps. It uses its own data and asks about unsaved changes first.
tutorial-step = Step { $step } of { $total }: { $name }
tutorial-waiting = The tutorial is waiting. Continue brings its data back.
tutorial-back = Back
tutorial-skip = Skip this step
tutorial-end = End for now
tutorial-finish = Finish
tutorial-failed = The tutorial could not be opened. { $cause }

## Said when the tutorial ends. $key opens the command palette.

tutorial-ended =
    { $project ->
        [yes] The tutorial has ended for now. Continue the tutorial is in the Tutorial tab and in the command palette. Your project is under Open recent.
       *[no] The tutorial has ended for now. Continue the tutorial is in the Tutorial tab and in the command palette.
    }
tutorial-refused = The tutorial is not offered again. You can start it in the Tutorial tab or in the command palette.
tutorial-finished = The tutorial is finished. You can start it again in the Tutorial tab or in the command palette.

## Step: a comfortable level.

tutorial-level = A comfortable level
tutorial-level-say =
    { $play ->
        [none] To hear the data, choose Play or pause in the command palette.
       *[other] To hear the data, press { $play }.
    }
tutorial-level-text = This is a year of made-up temperatures. A higher sound is a warmer month. Play it as often as you like, and use Louder and Softer until it is comfortable. This changes SONARITHM's own volume, not your computer's. If you cannot hear, skip this step.
tutorial-level-after = Louder and Softer are in the Tutorial tab. When the level is comfortable, choose This level is right.
tutorial-level-done = This level is right

## Step: start and stop.

tutorial-start-stop = Start and stop
tutorial-start-stop-say =
    { $keys ->
        [none] Choose Play or pause in the command palette, and then Stop all audio.
       *[other] Press { $play } to play, and then { $stop } to stop.
    }
tutorial-start-stop-text = Stop all audio silences everything that SONARITHM plays or says itself, from any place, also in a dialog. Try it now: play the data, then stop it. If the data ends first, you can still use Stop all audio.
tutorial-start-stop-after = All sound is stopped.

## Step: your own data.

tutorial-your-data = Your own data
tutorial-your-data-say =
    { $key ->
        [none] To open a file, choose Open a project, data or chart file in the command palette.
       *[other] To open a file of your own, press { $key }.
    }
tutorial-your-data-text = Open a data file, such as CSV. The File menu then has Choose what to hear: pick the value for the pitch there. Help says what you can do where you are.
# $key opens the help, or is "none".
tutorial-your-data-help =
    { $key ->
        [none] Help is in the command palette: Help for the focused element.
       *[other] Help is on { $key }.
    }

## The volume.

tutorial-louder = Louder
tutorial-softer = Softer
tutorial-volume = Volume { $value }
tutorial-volume-highest = Volume { $value }, the highest
tutorial-volume-lowest = Volume { $value }, the lowest
# Said once after the first sound of a new installation (HS-03). $key opens the palette.
tutorial-first-level =
    { $key ->
        [none] The volume starts low. Louder and Softer are in the command palette.
       *[other] The volume starts low. To change it, press { $key } and choose Louder or Softer.
    }
