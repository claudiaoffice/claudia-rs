# Ana and Ben type in one composes text on two devices (the first P2P cut, Taiga #1065; D3027, D3028, D3062, D3063,
# D3074). Agreed with the owner in a grilling on 2026-12-17. Each person's window talks only to their own device; the
# devices pass each other the steps, locks and presence. Offline work that is a branch is merged by itself in the cut
# (D3027's stand-in); offering it to the person is #1066, and an owner ending the lock of a vanished device is #1034.
Feature: Ana and Ben type in one text on two devices, and it comes out the same on both
  Ana and Ben see each other's caret, the words the other holds and what the other types there. A letter typed inside
  the other's held words is refused. When the connection breaks, both write on and are told; when it is back, each
  sees the other's words. When Ana's device is killed while she types, her words are there again after the restart,
  on both devices.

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
  Rule: When the connection breaks, both are told and write on, and once it is back each sees the other's words

    Scenario: When the connection breaks, each window says so within 5 seconds
      When the network between the two devices breaks
      Then within 5 seconds neither window shows the other's caret
      And both windows show "Not connected to other devices: what you write is kept and shared when they are back"
      And the connection indicators of both windows say they are not connected to other devices

    Scenario: Both write while apart, and once the connection is back the text is the same on both
      Given the network between the two devices is broken
      When Ana types " red" after "brown" and Ben types "!" after "away"
      Then Ana's window shows the paragraphs "The quick brown red fox jumps over the lazy dog" and "Far away"
      And Ben's window shows the paragraphs "The quick brown fox jumps over the lazy dog" and "Far away!"
      When the network is back
      Then within 5 seconds neither window shows "Not connected to other devices"
      And each window shows the other's caret again
      And both windows show the paragraphs "The quick brown red fox jumps over the lazy dog" and "Far away!"

  @extended @two-devices
  Rule: Apart, a lock lasts until the longest time; offline words wait for a lock held when they come back

    Scenario: The words Ben held when the connection broke stay held on Ana's device until the longest time
      Given Ben has just typed " big" after "lazy"
      And Ana's window marks the words around "lazy big" as held by Ben
      When the network between the two devices breaks
      Then Ana's window keeps the mark and " big" until the longest time since Ben's lock began
      And a letter Ana types after "the" meanwhile does not appear, and her window says "Ben is typing here"
      When the longest time has passed
      Then Ana's window shows neither the mark nor " big"
      When Ana types "x" after "the"
      Then her window shows "The quick brown fox jumps over thex lazy dog"
      When the network is back
      Then within 5 seconds both windows show "The quick brown fox jumps over thex lazy big dog"

    Scenario: When only Ben wrote while apart, his words simply arrive once the connection is back
      Given the network between the two devices is broken
      When Ben types "!" after "away"
      And the network is back
      Then within 5 seconds both windows show the paragraphs "The quick brown fox jumps over the lazy dog" and "Far away!"

    # Ben's offline work comes in as one merge, and a merge waits for the locks on what it touches, so all of it waits,
    # also the words far from Ana's (agreed for the cut; waiting for only the part touched is a question for #1063).
    Scenario: Ben's offline words reach Ana once the lock she holds when they come back has ended
      Given the network between the two devices is broken
      And Ben has typed "!" after "fox" and "!" after "away"
      When Ana types " red" after "brown"
      And the network is back while Ana goes on typing after "red" without a pause
      Then Ana's window shows neither "fox!" nor "away!"
      When Ana pauses longer than the idle time
      Then within 5 seconds both windows show the same paragraphs, with "fox!" and "Far away!"

  @core @two-devices
  Rule: When Ana's device is killed while she types, her words are there again after the restart, on both

    Scenario: Ana's words typed before her device was killed appear on both devices after it is started again
      Given Ana has just typed " red" after "brown"
      And Ben's window shows "The quick brown red fox jumps over the lazy dog" as Ana's typing
      When Ana's device is killed half a second after the last letter she typed
      Then Ana's window says it lost the connection to her device and refuses typing
      And within 5 seconds Ben's window no longer shows Ana's caret
      When Ana's device is started again
      Then Ana's window connects again by itself and shows "The quick brown red fox jumps over the lazy dog"
      And within 5 seconds Ben's window shows "The quick brown red fox jumps over the lazy dog" with no mark
      When Ana types "s" after "dog"
      Then within a second both windows show "The quick brown red fox jumps over the lazy dogs"

  @extended @two-devices
  Rule: While Ana's device is down, her lock lasts on Ben's device until the longest time

    Scenario: Ben may type in Ana's words once her lock has run out, and after her restart both are kept
      Given Ana has just typed " red" after "brown"
      When Ana's device is killed half a second after the last letter she typed
      Then Ben's window keeps the mark and " red" until the longest time since Ana's lock began
      And a letter Ben types after "quick" meanwhile does not appear, and his window says "Ana is typing here"
      When the longest time has passed
      Then Ben's window shows "The quick brown fox jumps over the lazy dog" with no mark
      When Ben types "x" after "quick"
      And Ana's device is started again
      Then within 5 seconds both windows show "The quickx brown red fox jumps over the lazy dog"
