# Ana and Ben type in one composes text on two devices (the first P2P cut, Taiga #1065; D3027, D3028, D3061, D3062,
# D3063, D3074; #1099). Agreed with the owner in a grilling on 2026-12-17 and 18. Each person's window talks only to
# their own device; the devices pass each other the steps, locks and presence. A device that hears from no other
# device for a few seconds is apart: what its person types from then on starts a branch of its own. When the devices
# meet again, a branch stays on main as it is if nobody else wrote while apart; if both did, each branch stays a
# branch, unmerged, and each person goes on on their own (#1099, superseding D3027's merge by itself in part). Locks
# and presence hold only between people on one branch (D3061). Offering a branch for merging is #1066; an owner ending
# the lock of a vanished device is #1034.
Feature: Ana and Ben type in one text on two devices, see each other, and lose nothing apart
  Ana and Ben see each other's caret, the words the other holds and what the other types there. A letter typed inside
  the other's held words is refused. When the connection breaks, both write on and are told. When it is back, what
  only one of them wrote while apart arrives for both; when both wrote, each goes on with their own work, and is told
  that the other's can be merged later. When Ana's device is killed while she types, her words are there again after
  the restart, on both devices.

  Background:
    Given Ana's device and Ben's device are connected to each other
    And Ana has a new composes document "cut" on her device, and Ben's device has it too
    And each device locks 3 words on each side of the caret, never beyond the caret's paragraph
    And on each device a lock ends after 2 seconds without typing, and lasts at most 10 seconds
    And Ana and Ben each have the document open in a window on their own device
    And Ana has written "The quick brown fox jumps over the lazy dog" and "Far away" in two paragraphs
    And Ben's window shows the same two paragraphs

  @core @two-devices
  Rule: Ana and Ben see each other and type at the same time

    Scenario: Ana and Ben type in different paragraphs at once, and the text is the same on both
      When Ana types " red" after "brown" and Ben types "!" after "away" at the same time
      Then within a second both windows show the paragraphs "The quick brown red fox jumps over the lazy dog" and "Far away!"

    Scenario: Ben sees Ana's caret with her name, even when she does not type
      When Ana puts her caret after "lazy"
      Then within a second Ben's window shows Ana's caret after "lazy", with her name

    Scenario: Ben sees the words Ana holds, and her typing as she types
      When Ana types " red" after "brown"
      Then within a second Ben's window marks the words around "brown red" as held by Ana
      And Ben's window shows "The quick brown red fox jumps over the lazy dog" before the idle time has passed

    Scenario: A letter Ben types inside the words Ana holds never appears, and his window says why
      Given Ana has just typed " red" after "brown"
      And Ben's window marks the words around "brown red" as held by Ana
      When Ben types "x" after "quick"
      Then the "x" does not appear in either window
      And Ben's window says "Ana is typing here" next to his caret, for a few seconds

    Scenario: After Ana pauses longer than the idle time, Ben may type there
      Given Ana has just typed " red" after "brown"
      When the idle time passes
      Then Ben's window shows no mark
      When Ben types "x" after "quick"
      Then within a second both windows show "The quickx brown red fox jumps over the lazy dog"

  @extended @two-devices
  Rule: When both start typing at one place before either knows of the other, one waits, and both are told

    # Both devices take a lock; one wins by a rule neither person sees (D3062), so the scenario does not say whose.
    # The other's words are a pending step (glossary): only their author sees them, marked, until the lock ends.
    Scenario: The words of the one whose lock lost wait for the other's, and then both are in the text
      When Ana types " red" after "brown" and Ben types " big" after "brown" at the same moment
      Then one of them, whose lock lost, sees their words marked as waiting for the other
      And the other does not see those words
      And a letter the one who waits types there again is refused, with a note that the other is typing here
      When the one whose lock won pauses longer than the idle time
      Then both windows show the same text, with both " red" and " big" after "brown"
      And both windows show a short note that the words of the one whose lock lost waited for the other's

  @core @two-devices
  Rule: When the connection breaks, both are told and write on; once it is back, what only one wrote arrives for both

    Scenario: When the connection breaks, each window says so within 5 seconds
      When the network between the two devices breaks
      Then within 5 seconds neither window shows the other's caret
      And both windows show "Not connected to other devices: what you write is kept and shared when they are back"
      And the connection indicators of both windows say they are not connected to other devices

    Scenario: When only Ben wrote while apart, his words arrive once the connection is back
      Given the network between the two devices is broken
      And both windows show "Not connected to other devices"
      When Ben types "!" after "away"
      And the network is back
      Then within 5 seconds neither window shows "Not connected to other devices"
      And each window shows the other's caret again
      And both windows show the paragraphs "The quick brown fox jumps over the lazy dog" and "Far away!"
      And neither window says that the other also wrote while they were apart

  @core @two-devices
  Rule: When both wrote while apart, each goes on with their own work, and is told of the other's

    # Both works stay branches, unmerged, until #1066 offers merging; main keeps the text from before the break. Each
    # person stays on their own branch, so from then on there are no locks and no presence between them.
    Scenario: Both write while apart, and once the connection is back each keeps their own text and is told
      Given the network between the two devices is broken
      And both windows show "Not connected to other devices"
      When Ana types " red" after "brown" and Ben types "!" after "away"
      And the network is back
      Then within 5 seconds neither window shows "Not connected to other devices"
      And Ana's window shows the paragraphs "The quick brown red fox jumps over the lazy dog" and "Far away"
      And Ben's window shows the paragraphs "The quick brown fox jumps over the lazy dog" and "Far away!"
      And Ana's window says "Ben also wrote while you were apart, merging his work from his branch into yours becomes possible later"
      And Ben's window says "Ana also wrote while you were apart, merging her work from her branch into yours becomes possible later"
      And neither window shows the other's caret
      When Ana types "s" after "dog"
      Then Ben's window still shows "The quick brown fox jumps over the lazy dog", with no mark

  @extended @two-devices
  Rule: Apart, nobody's words are lost, and what is held ends when a device is apart

    Scenario: A sentence Ana deletes while apart stays deleted for her, and Ben's change to it stays his
      Given Ana has also written "It rained all day." as a third paragraph, and Ben's window shows it
      And the network between the two devices is broken
      And both windows show "Not connected to other devices"
      When Ana deletes "It rained all day."
      And Ben types " hard" after "rained"
      And the network is back
      Then within 5 seconds Ana's window shows no "It rained" and no "hard"
      And Ben's window shows "It rained hard all day."
      And both windows say that the other also wrote while they were apart

    Scenario: The words Ben held when the connection broke are held on Ana's device only until it is apart
      Given Ben has just typed " big" after "lazy"
      And Ana's window marks the words around "lazy big" as held by Ben
      When the network between the two devices breaks
      Then a letter Ana types after "the" before her window shows "Not connected to other devices" does not appear
      When her window shows "Not connected to other devices"
      Then it shows neither the mark nor " big"
      When Ana types "x" after "the"
      Then her window shows "The quick brown fox jumps over thex lazy dog"
      When the network is back
      Then within 5 seconds Ana's window shows "The quick brown fox jumps over thex lazy dog"
      And Ben's window shows "The quick brown fox jumps over the lazy big dog"
      And both windows say that the other also wrote while they were apart

    # Each device decides on what it had when it caught up: what Ana types after the connection is back is not writing
    # while apart, and does not turn Ben's words into a branch.
    Scenario: Ana typing at once when the connection is back does not keep Ben's words from her
      Given the network between the two devices is broken
      And both windows show "Not connected to other devices"
      And Ben has typed "!" after "away"
      When the network is back
      And Ana types " red" after "brown" at once
      Then within 5 seconds both windows show the paragraphs "The quick brown red fox jumps over the lazy dog" and "Far away!"
      And neither window says that the other also wrote while they were apart

  @core @two-devices
  Rule: When Ana's device is killed while she types, her words are there again after the restart, on both

    Scenario: Ana's words typed before her device was killed appear on both devices after it is started again
      Given Ana has just typed " red" after "brown"
      And Ben's window shows "The quick brown red fox jumps over the lazy dog" as Ana's typing
      When Ana's device is killed half a second after the last letter she typed
      Then Ana's window says it lost the connection to her device and refuses typing
      And within 5 seconds Ben's window shows "Not connected to other devices", and neither Ana's caret nor her mark
      When Ana's device is started again
      Then Ana's window connects again by itself and shows "The quick brown red fox jumps over the lazy dog"
      And within 5 seconds Ben's window shows "The quick brown red fox jumps over the lazy dog" with no mark
      When Ana types "s" after "dog"
      Then within a second both windows show "The quick brown red fox jumps over the lazy dogs"

  @extended @two-devices
  Rule: While Ana's device is down, Ben may type in her words once his device is apart

    # Ana's words are made on main when her device starts again, before it connects; Ben's typing while apart is then
    # his own branch, as main went on.
    Scenario: Ben types in Ana's words while her device is down, and after her restart each keeps their own
      Given Ana has just typed " red" after "brown"
      When Ana's device is killed half a second after the last letter she typed
      And Ben's window shows "Not connected to other devices"
      Then Ben's window shows "The quick brown fox jumps over the lazy dog" with no mark
      When Ben types "x" after "quick"
      And Ana's device is started again
      Then within 5 seconds Ana's window shows "The quick brown red fox jumps over the lazy dog"
      And Ben's window shows "The quickx brown fox jumps over the lazy dog"
      And both windows say that the other also wrote while they were apart
