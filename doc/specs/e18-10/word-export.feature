# E18.10: exporting a text to Word (task 1235). Agreed by the owner, Dec 28, 2026.
# OpenDocument gets the same scenarios once claudia can read and write it (task 1234).
Feature: I export a text for someone who uses Word or LibreOffice
  Ben doesn't use claudia. Ana gives him her text with File > Export as a Word file, which he can open in Word or LibreOffice.
  The file is a copy that anyone can read. The document in claudia stays as it is.

  Background:
    Given Ana has "Report" open, with the paragraphs "Dear Ben," and "Meet me at noon."

  @core
  Rule: Ben reads what Ana sees

    @must-not-break:E18.10
    Scenario: Ana exports a text to Word
      When Ana chooses File > Export, picks Word and presses "Export"
      Then "Report.docx" is saved on her computer, and claudia says that everything in the text is in the file
      When Ben opens "Report.docx" in Word or LibreOffice
      Then he reads "Dear Ben," and "Meet me at noon." as two paragraphs

    @must-not-break:E18.10
    Scenario: The words Ana typed just now
      When Ana types " Bring bread." at the end and exports the text at once
      Then "Bring bread." is in the file

    Scenario: Cem is typing in the same text
      Given Cem has "Report" open too, and has just typed "Hurry! " before "Meet", which Ana's window shows
      When Ana exports the text
      Then "Hurry! Meet me at noon." is in the file
      And Cem goes on typing, and notices nothing

    Scenario: Ana and Cem have each written while they were apart
      Given Ana has written "By train." and Cem "By car." while their devices weren't connected
      And each of them still sees only their own words
      When Ana exports the text
      Then "By train." is in the file, and "By car." isn't

    Scenario Outline: Words that are easily damaged on the way
      Given Ana's text has <words>
      When she exports it
      Then Ben reads <words> in Word and LibreOffice as she wrote them

      Examples:
        | words                                         |
        | "Grüße, Žofie" and "你好"                      |
        | "🙂" and "👩‍👩‍👧"                                 |
        | "a < b & c > d"                               |
        | two spaces between two words, and a tab       |
        | an empty paragraph between two others         |
        | a line that ends early within its paragraph   |

    Scenario: An empty text
      Given Ana has a new document with nothing in it
      When she exports it
      Then Ben can open the file, and it is empty

  @core
  Rule: The file has the text, and nothing else of the document

    @must-not-break:E18.10
    Scenario: What Ana deleted isn't in the file
      Given Ana has typed "Ben is always late." and deleted it
      When she exports the text
      Then nobody finds "Ben is always late." in the file, whatever program they use

    Scenario: The file doesn't say who wrote the text
      Given Ana and Cem have both written in "Report"
      When Ana exports it
      Then neither name is in the file, unless the text itself has it
      And before she exported it, claudia had said that the history, the chat and who wrote what stay in claudia

    Scenario: The document stays as it is
      When Ana exports "Report"
      Then its text and its history are unchanged

  @core
  Rule: If the file can't hold something, Ana knows before it is saved
    # A Word file can hold everything that a text in claudia has today, so nobody sees this list yet. It is built now
    # and tried with a made-up loss. Each later feature that Word can't hold adds its own scenario here.

    Scenario: Ana saves the file all the same
      Given the text has something that a Word file can't hold
      When Ana exports it
      Then claudia names what won't be in the file, and what will be changed in it
      And no file has been saved yet
      When she presses "Save"
      Then the file is saved

    Scenario: Ana cancels
      Given claudia has told Ana what the file can't hold
      When she presses "Cancel"
      Then no file has been saved

    Scenario: Ana picks another format
      Given claudia has told Ana what the file can't hold
      When she presses "Other format…"
      Then she can choose the format again, and no file has been saved

  @core
  Rule: What comes back is the same

    @must-not-break:E18.10
    Scenario: Ben sends the file back unchanged
      Given Ana has exported "Report" to Word
      When Ben sends the file back unchanged and Ana imports it
      Then claudia says that everything in the file comes along
      And the new document has the same paragraphs as "Report"

    Scenario: Ben corrects a word in LibreOffice
      Given Ana has exported "Report" to Word
      When Ben changes "noon" to "one" in LibreOffice, saves the file and sends it back
      And Ana imports it
      Then the new document has the paragraphs "Dear Ben," and "Meet me at one."
      And "Report" still has "Meet me at noon."

  @core
  Rule: Who can read a text can export it

    Scenario: Carla may only look
      Given Carla is a user of "Report" who may only look
      When she exports it
      Then the file has the text she reads

    Scenario: Ana's device is locked
      Given claudia is locked on Ana's laptop
      Then nobody can export "Report" there before Ana has unlocked it

  @extended
  Rule: Saving works out, or claudia says why not

    Scenario: A name that a file can't have
      Given Ana's document is called "Costs 1/2: draft?"
      When she exports it
      Then the file is saved under a name as close to it as the computer allows, and it ends in ".docx"

    Scenario: The file can't be made
      Given Ana has chosen Word and pressed "Export"
      When something goes wrong before the file is ready
      Then claudia says that the file wasn't saved, and she can try again

    Scenario: A very long text
      Given Ana's text is as long as claudia allows
      When she exports it
      Then she and Cem can go on typing while the file is made
