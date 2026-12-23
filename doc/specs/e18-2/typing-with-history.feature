# E18.2: the web UI opens a document from the Rust core, with history. Agreed with the owner on 2026-12-23.
Feature: I create a text on the front page, type in composes, and see what I did in the history
  Ana starts claudia on her own computer, creates a text, and writes in the composes window as it is designed. What she
  types is kept, and History & Chat says what she did.

  @core
  Rule: From starting claudia to an empty text

    Scenario: Starting claudia shows the front page of composes
      When Ana starts claudia and opens its address in the browser
      Then she sees the front page of composes

    @must-not-break:E18.2
    Scenario: Ana creates a text and lands in the composes window
      Given Ana is on the front page
      When she enters the document name "Thesis", her name "Ana" and a password
      And she clicks "Create document"
      Then she sees the composes window with its menus, style bar, empty page, and History & Chat
      And the window shows the document name "Thesis"
      And her caret is on the page

    Scenario: The text is in the list and opens again after claudia was restarted
      Given Ana has created "Thesis" and typed "Hello world"
      When claudia is stopped and started again
      And Ana chooses "Thesis" from the list on the front page and opens it
      Then the page reads "Hello world"
      And the history shows the same lines as before

  @core
  Rule: What Ana types appears on the page at once, and in the history after a short pause

    Scenario: Typing gives one line in the history
      Given Ana has created the text "Thesis"
      When she types "Hello world" and pauses
      Then the page reads "Hello world"
      And the history has one new line, with her name, the time, and that she typed "Hello world"

    Scenario: Going on after a pause gives a second line
      Given Ana has typed "Hello" and paused
      When she types " world" and pauses
      Then the page reads "Hello world"
      And the history has one new line, that she typed " world"

    Scenario: Enter gives a line of its own
      Given Ana has created the text "Thesis"
      When she types "One", presses Enter, types "Two" and pauses
      Then the page shows the paragraphs "One" and "Two"
      And the history has three new lines: typed "One", new paragraph, typed "Two"

    Scenario: Letters typed and deleted again before a pause leave no trace in the history
      Given Ana has created the text "Thesis"
      When she types "teh", presses Backspace twice, types "he" and pauses
      Then the history has one new line, that she typed "the"

    Scenario: Deleting words says which
      Given Ana has typed "Hello world" and paused
      When she selects " world", presses Delete and pauses
      Then the page reads "Hello"
      And the history has one new line, that she deleted " world"

  @extended
  Rule: What is not built yet is shown, and says so when used

    Scenario: Ana uses a command that is not built yet
      Given Ana is in the composes window
      When she chooses a style for her paragraph
      Then the window says that this is not in this build yet
      And her text is unchanged

    Scenario: Ana's second window shows the same history
      Given Ana has "Thesis" open in two windows
      When she types "Hello" in the first and pauses
      Then both windows show the same new line in the history
