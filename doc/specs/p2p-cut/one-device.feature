# Typing in composes on one device, in one window and in two (the first P2P cut, Taiga #1057; D3028, D3069, D3073).
# Agreed with the owner in a grilling on 2026-12-17. In the cut a device has one author, so both windows are Ana's,
# and a device keeps one lock at a time: it follows the window that typed last.
Feature: I type in composes, and my other window shows where I type and keeps out of it
  Ana writes in composes on her own device. What she types is kept as she types it, Enter and Backspace make and join
  paragraphs, and a pause changes nothing for her. With the document open in a second window, that window marks the
  words she holds in the first, shows them as she types, and refuses a letter typed inside them; typing elsewhere in
  the second window takes the lock over.

  Background:
    Given a new composes document "cut" on Ana's device
    And the device locks 3 words on each side of the caret, never beyond the caret's paragraph
    And a lock ends after 2 seconds without typing, and lasts at most 10 seconds

  @core
  Rule: What Ana types is kept as she types it

    Scenario: What Ana types is in the text when she opens the document again
      Given Ana has the document open in a window
      When she types "Hello world"
      And she closes the window and opens the document again
      Then the text reads "Hello world"

    Scenario: What Ana types is in the text after her device is stopped and started again
      Given Ana has the document open in a window
      When she types "Hello world"
      And her device is stopped and started again
      And she opens the document again
      Then the text reads "Hello world"

    Scenario: Letters typed and deleted again leave only what stays
      Given Ana has the document open in a window
      When she types "teh", presses Backspace twice and types "he"
      Then the text reads "the"

    Scenario: A pause longer than the idle time changes nothing for Ana
      Given Ana has the document open in a window
      When she types "Hello"
      And the idle time passes
      And she types " world"
      Then the text reads "Hello world"
      And her window shows no mark on her own words

  @core
  Rule: Enter makes a paragraph, Backspace and Delete join two

    Scenario: Enter in the middle of a paragraph splits it
      Given Ana has written "Hello world"
      And her caret is after "Hello"
      When she presses Enter
      Then the paragraphs read "Hello" and " world"
      And her caret is at the start of " world"

    Scenario: Enter at the start of a paragraph puts an empty paragraph above it
      Given Ana has written "Hello"
      And her caret is at the start of "Hello"
      When she presses Enter
      Then the paragraphs read "" and "Hello"
      And her caret is at the start of "Hello"

    Scenario: Backspace at the start of a paragraph joins it to the one above
      Given Ana has written "Hello" and "world" in two paragraphs
      And her caret is at the start of "world"
      When she presses Backspace
      Then the paragraphs read "Helloworld"
      And her caret is after "Hello"

    Scenario: Backspace at the start of the first paragraph does nothing
      Given Ana has written "Hello" and "world" in two paragraphs
      And her caret is at the start of "Hello"
      When she presses Backspace
      Then the paragraphs read "Hello" and "world"

    Scenario: Delete at the end of a paragraph joins the next one to it
      Given Ana has written "Hello" and "world" in two paragraphs
      And her caret is at the end of "Hello"
      When she presses Delete
      Then the paragraphs read "Helloworld"

    Scenario: Typing over a selection across two paragraphs replaces it
      Given Ana has written "One two" and "three four" in two paragraphs
      When she selects from the start of "two" to the end of "three"
      And she types "and"
      Then the paragraphs read "One and four"

  @core @two-users
  Rule: Ana's second window shows the words she holds in the first, and keeps out of them

    Background:
      Given Ana has the document open in a first and a second window
      And she has written "The quick brown fox jumps over the lazy dog" in her first window

    Scenario: The second window marks the words Ana holds in the first, and shows them as she types
      When Ana types " red" after "brown" in her first window
      Then her second window marks the words around "brown red" as held by her in another window
      And her second window shows "The quick brown red fox jumps over the lazy dog" before the idle time has passed
      And her first window shows no mark

    Scenario: A letter typed inside the words held in the other window never appears, and the window says why
      Given Ana has just typed " red" after "brown" in her first window
      When she types "x" after "quick" in her second window
      Then the "x" does not appear in either window
      And her second window says "You are typing here in another window" next to its caret, for a few seconds
      And the text reads "The quick brown red fox jumps over the lazy dog"

    Scenario: After a pause longer than the idle time, the second window may type there
      Given Ana has just typed " red" after "brown" in her first window
      When the idle time passes
      Then her second window shows no mark
      When she types "x" after "quick" in her second window
      Then the text reads "The quickx brown red fox jumps over the lazy dog"

    Scenario: Typing outside the held words in the second window takes the lock over
      Given Ana has written "Far away" as a second paragraph in her first window
      And she has just typed " red" after "brown" in her first window
      When she types "!" after "away" in her second window
      Then the paragraphs read "The quick brown red fox jumps over the lazy dog" and "Far away!"
      And her first window marks the words around "away!" as held by her in another window
      And her second window shows no mark

    Scenario: The lock moves with the caret
      Given Ana has just typed " red" after "brown" in her first window
      When she moves her caret in her first window to the end of "dog" with the arrow keys and types "s"
      Then her second window marks the words around "dogs" as held by her in another window
      And her second window shows no mark around "brown red"

    Scenario: Typing on past the longest time hands the lock over without a gap
      When Ana types without a pause in her first window, after "dog", for longer than the longest time
      And she types "x" after "lazy" in her second window again and again meanwhile
      Then every letter she typed in her first window is in the text once, in the order she typed it
      And her second window marked the words she held the whole time, without a gap
      And no "x" appears in either window

    Scenario: Closing the window Ana types in keeps her text and ends the lock at once
      Given Ana has just typed " red" after "brown" in her first window
      When she closes her first window before the idle time has passed
      Then her second window shows "The quick brown red fox jumps over the lazy dog" with no mark
      When she types "x" after "quick" in her second window at once
      Then the text reads "The quickx brown red fox jumps over the lazy dog"

    Scenario: Reloading the window Ana types in keeps her text
      Given Ana has just typed " red" after "brown" in her first window
      When she reloads her first window before the idle time has passed
      Then both windows show "The quick brown red fox jumps over the lazy dog"

  @core @two-users
  Rule: The lock never reaches beyond the caret's paragraph

    Background:
      Given Ana has the document open in a first and a second window
      And she has written "Hello" and "world" in two paragraphs in her first window

    Scenario: The end of one paragraph and the start of the next can be typed in at once
      When Ana types " there" after "Hello" in her first window
      And she types "big " at the start of "world" in her second window before the idle time has passed
      Then the paragraphs read "Hello there" and "big world"

    Scenario: Backspace at the start of a paragraph joins it to one whose end is held in the other window
      Given Ana has just typed " there" after "Hello" in her first window
      When she presses Backspace at the start of "world" in her second window
      Then the paragraphs read "Hello thereworld"

  @extended @two-users
  Rule: When both windows type at the same place at the same moment, the device keeps one

    # Letters show at once as typed and never wait for the device. Only in this race, before either window knows the
    # other's lock, may a refused letter show for a moment and vanish.
    Scenario: The letter that reaches the device first stays, the other vanishes with the note
      Given Ana has the document open in a first and a second window
      And she has written "Hello world"
      When she types "a" after "Hello" in her first window and "b" after "Hello" in her second window at the same moment
      Then the text reads either "Helloa world" or "Hellob world", the same in both windows
      And the window whose letter vanished says "You are typing here in another window" next to its caret
