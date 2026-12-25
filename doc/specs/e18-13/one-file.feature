# E18.13: a document is a single file on a device. Agreed by the owner, Dec 23, 2026.
Feature: Each document is one file, so that I can find it, copy it, back it up and pass it on
  Ana works on her own computer. Her documents are in the working folder, Documents/Claudia, each as one file.

  @core
  Rule: A new document is one file in the working folder

    @must-not-break:E18.13
    Scenario: Ana finds exactly one file for her document
      When Ana creates the text "Thesis", types "Hello world" and closes the window
      Then the working folder holds exactly one file for it, "Thesis.claudia"

    Scenario: A second document of the same name gets a file of its own
      Given Ana has created the text "Thesis"
      When she creates another text "Thesis"
      Then the working folder holds "Thesis.claudia" and "Thesis 2.claudia"
      And the front page lists "Thesis" twice

    Scenario: Ana sets another working folder
      Given Ana has created the text "Thesis"
      When she sets another working folder in the settings file and starts claudia again
      Then the front page does not list "Thesis"
      And a text she creates now is a file in the new folder
      And "Thesis.claudia" is still in the old one

    @extended
    Scenario: A second claudia on the same working folder does not start
      Given Ana's claudia runs
      When she starts another claudia that is set to the same working folder
      Then it says that another claudia uses the folder, and stops

  @core
  Rule: A file put into the working folder is a document there

    Scenario: Ben puts Ana's file into his working folder
      Given Ana has typed "Hello world" in "Thesis"
      When Ben copies "Thesis.claudia" into his working folder while his claudia runs
      Then "Thesis" appears on his front page
      And it opens with "Hello world" and the history of what Ana did

    Scenario: A renamed file is still the same document
      When Ana renames "Thesis.claudia" to "Old.claudia"
      Then the front page still lists it as "Thesis", and it opens

    Scenario: A file taken out of the folder leaves the front page
      When Ana moves "Thesis.claudia" to another folder
      Then the front page does not list "Thesis"

    Scenario: Yesterday's backup shows yesterday's text
      Given Ana kept a copy of "Thesis.claudia" when it read "Hello"
      And it reads "Hello world" now
      When she puts the copy back in its place and opens "Thesis"
      Then the page reads "Hello"
      And she can go on typing

    @extended
    Scenario: Ana and Ben both write in their copies
      Given Ben has a copy of "Thesis.claudia" in his working folder
      And Ana and Ben have both written in it while their devices were not connected
      When their devices connect
      Then nothing is mixed, and each is told that the other has written too

  @core
  Rule: A copy made while someone is typing works like any other

    @must-not-break:E18.13
    Scenario: Ben edits the words Ana was typing in when he copied the file
      Given Ana is typing in the first paragraph of "Thesis"
      When Ben copies the file, opens it on his device and changes the first paragraph
      Then he sees what he wrote, also after he opens it again
      And the words Ana had not finished are not in his copy

  # Agreed by the owner, Dec 24, 2026, in place of a conflict shown on the front page.
  @core
  Rule: When a document has several files, claudia asks on opening which way to go on

    Scenario: The front page stays quiet
      Given Ana has worked on "Thesis.claudia"
      When she copies it to "Thesis copy.claudia" in the same folder
      Then the front page lists "Thesis" once, and says nothing of two files

    Scenario: Ana goes on with the file she used
      Given "Thesis" has the files "Thesis.claudia", which Ana has worked on, and "Thesis copy.claudia"
      When she opens "Thesis"
      Then she is told that it has 2 files, and "Thesis.claudia" is chosen
      When she presses "Open"
      Then "Thesis" opens with the text of "Thesis.claudia"
      And "Thesis copy.claudia" is in the folder "Set aside", unchanged
      And the next time "Thesis" opens without a question

    Scenario: claudia has used none of ten files, so Ben chooses
      Given Ben has put ten files of "Thesis" into his working folder
      When he opens "Thesis"
      Then no file is chosen, and the list starts with the one changed last
      When he chooses one and presses "Open"
      Then "Thesis" opens with the text of that file
      And the other nine are in the folder "Set aside"

    @extended
    Scenario: Ana cancels
      Given "Thesis" has two files
      When Ana opens it and presses "Cancel"
      Then "Thesis" does not open, and both files are where they were

    @extended
    Scenario: The chosen file does not open
      Given "Thesis" has two files
      When Ana chooses one that cannot be opened
      Then she is told so and can choose the other, and no file was moved

    @extended
    Scenario: Merging is offered, but not built yet
      Given "Thesis" has two files
      When Ana opens it, chooses to merge and presses "Open"
      Then she is told "This is not in this build yet.", and no file was moved

    Scenario: Taking one file away by hand
      Given "Thesis" has two files
      When Ana moves one of them to another folder and opens "Thesis"
      Then it opens without a question

  @core
  Rule: claudia says so when the file of an open document goes away

    @must-not-break:E18.13
    Scenario: The file is deleted while Ana has it open
      Given Ana has "Thesis" open
      When she deletes "Thesis.claudia"
      Then the window says that the file is gone, and she can't type any further

    Scenario: The file is replaced while Ana has it open
      Given Ana has "Thesis" open
      When she puts another file in place of "Thesis.claudia"
      Then the window says that the file was replaced, and she can't type any further
      And the file she put there is unchanged

    Scenario: The file is only renamed
      Given Ana has "Thesis" open
      When she renames "Thesis.claudia" to "Old.claudia"
      Then she can go on typing, and what she types is in "Old.claudia"
