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

## Practice, in the steps "High is more" and "Read a value": the person answers, and then
## learns what it was. The feedback is two facts. It never says "right" or "wrong", and it
## neither counts nor praises.

tutorial-round =
    { $of ->
        [none] Round { $round }
       *[other] Round { $round } of { $of }
    }
tutorial-answer = Answer
tutorial-another = Next one
tutorial-one-more = One more
tutorial-go-on = Go on
# Said before the question of a further round.
tutorial-other-data = Other data.
# Said once, after the first playback, when the focus is not in the Tutorial tab.
tutorial-answer-hint = Your answer goes into the Tutorial tab.
# For someone who cannot hear. In the steps of practice it is behind a button, because it
# answers a question. $month is a number from 1 to 12.
tutorial-sound = The sound rises until month { $month }, and then it falls.
tutorial-sound-title = The sound in words

## Step: high is more.

tutorial-high-is-more = High is more
tutorial-high-is-more-question = Where is it warmest: at the start, in the middle or at the end?
tutorial-high-is-more-say =
    { $play ->
        [none] To hear the data, choose Play or pause in the command palette.
       *[other] To hear the data, press { $play }.
    }
tutorial-high-is-more-text = This is another year of made-up temperatures, from month 1 to month 12. A higher sound is a warmer month. Play it as often as you like, then answer. If you cannot hear, open The sound in words, or skip this step.
tutorial-high-is-more-start = At the start
tutorial-high-is-more-middle = In the middle
tutorial-high-is-more-end = At the end
tutorial-high-is-more-again = Choose one of the three.
# $was and $said are "start", "middle" or "end".
tutorial-high-is-more-was =
    { $was ->
        [start] It was warmest at the start.
        [middle] It was warmest in the middle.
       *[end] It was warmest at the end.
    } { $said ->
        [start] You said at the start.
        [middle] You said in the middle.
       *[end] You said at the end.
    }
tutorial-high-is-more-same =
    { $was ->
        [start] It was warmest at the start, as you said.
        [middle] It was warmest in the middle, as you said.
       *[end] It was warmest at the end, as you said.
    }

## Step: read a value.

tutorial-read-value = Read a value
tutorial-read-value-question = About how many degrees is it in month { $month }?
tutorial-read-value-say =
    { $play ->
        [none] To hear the data, choose Play or pause in the command palette.
       *[other] To hear the data, press { $play }.
    }
tutorial-read-value-text = Each round has other data, from month 1 to month 12. The temperatures are between 0 and 30 degrees, and the same pitch always means the same temperature. Play the data as often as you like, then type a number. After your answer you learn what it was, and you can play the same data again. There are { $rounds } rounds, and you can go on at any time. If you cannot hear, skip this step.
# The name of the field for the answer.
tutorial-read-value-field = Degrees in month { $month }
tutorial-read-value-again = Type one number, such as 12 or 12.5.
tutorial-read-value-was =
    { $was ->
        [one] It was { $was } degree. You said { $said }.
       *[other] It was { $was } degrees. You said { $said }.
    }
tutorial-read-value-same =
    { $was ->
        [one] It was { $was } degree, as you said.
       *[other] It was { $was } degrees, as you said.
    }
# Not shown. The words that may stand beside the number that somebody types, in lower case
# with a space between them: "about 21 degrees". An answer with any other word is asked again.
# Leave out the names of other units, such as Fahrenheit.
tutorial-read-value-words = about around roughly approximately circa ca degree degrees deg celsius centigrade c

## Step: move through the chart. $explorer goes to the chart explorer, and $key is the key for
## the next thing to do there. A part is said as soon as the one before it is done.

# The name of an arrow key, as it is said and shown: "press Down arrow", "press Ctrl+Up arrow".
tutorial-arrow =
    { $key ->
        [ArrowUp] Up arrow
        [ArrowDown] Down arrow
        [ArrowLeft] Left arrow
       *[ArrowRight] Right arrow
    }
tutorial-move = Move through the chart
tutorial-move-say =
    { $keys ->
        [none] Choose Go to the chart explorer in the command palette, and then Into the next level, until you hear one month.
       *[other] Press { $explorer } to go to the chart explorer. Then press { $key } until you hear one month.
    }
tutorial-move-say-1 =
    { $keys ->
        [none] This is one month. Choose Next at this level in the command palette, until you hear Last.
       *[other] This is one month. Press { $key } to hear the next ones, until you hear Last.
    }
tutorial-move-text = The chart explorer is in the Plot tab. Down goes from all the data to a series, a segment and one month. Left and right go from month to month: you hear the sound of the month, and then its value. When there is nothing further, you hear a short sound and First or Last.

## Step: ask the chart. Its keys work in the chart explorer.

tutorial-ask = Ask the chart
tutorial-ask-say =
    { $keys ->
        [none] To go to the warmest month, choose Go to the maximum in the command palette.
       *[other] In the chart explorer, press { $key } to go to the warmest month.
    }
tutorial-ask-say-1 =
    { $keys ->
        [none] This is the warmest month. To hear where you are, choose Where am I in the command palette.
       *[other] This is the warmest month. Press { $key } to hear where you are.
    }
tutorial-ask-say-2 =
    { $keys ->
        [none] You can ask that at any time. To go to month { $month }, choose Go to an x value in the command palette, type { $month } and press Enter.
       *[other] You can ask that at any time. To go to month { $month }, press { $key }, type { $month } and press Enter.
    }
tutorial-ask-text =
    { $explorer ->
        [none] These keys work in the chart explorer. Go to the chart explorer is in the command palette.
       *[other] These keys work in the chart explorer. Press { $explorer } to go there.
    } Beside it is the Ask button: it answers more questions about the data, such as its lowest value or its mean.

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
