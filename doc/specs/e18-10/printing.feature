# E18.10: printing a text (task 1239). Agreed by the owner, Dec 30, 2026.
# The preview and its look exist already, from the predecessor. New is that they work on the device, without a server.
# claudia's part ends where the computer's own print dialog begins: printer, copies and both sides are chosen there.
Feature: I print a text
  Ana wants "Report" on paper. With File > Print she sees the pages first, exactly as they will come out of the printer.
  From there she prints them or saves them as a PDF.

  Background:
    Given Ana has "Report" open, with more text than fits on one page

  @core
  Rule: The pages Ana sees are the pages she gets

    @must-not-break:E18.10
    Scenario: Ana prints
      When Ana chooses File > Print
      Then she sees the pages of "Report" in place of the text, and how many there are
      When she presses "Print…"
      Then her computer's print dialog opens with the same pages

    @must-not-break:E18.10
    Scenario: Ana saves a PDF
      When Ana opens the print preview and presses "Download PDF"
      Then "Report.pdf" is saved on her computer
      And it has as many pages as the preview, and each page has the same lines

    @must-not-break:E18.10
    Scenario: Ben searches the PDF
      Given Ana has saved "Report" as a PDF, and the text has "Grüße, Žofie"
      When Ben opens the PDF and searches for "Žofie"
      Then he finds it, and can select and copy it

    Scenario: The words Ana typed just now
      When Ana types "Bring bread." at the end and opens the print preview at once
      Then "Bring bread." is on the last page

    Scenario: Without the internet
      Given Ana's laptop isn't connected to anything
      When she opens the print preview
      Then she sees the same pages as when it is connected

    Scenario: An empty text
      Given Ana has a new document with nothing in it
      When she opens the print preview
      Then she sees one empty page

  @core
  Rule: Ana chooses how the pages look, and the preview follows

    @must-not-break:E18.10
    Scenario Outline: Ana changes the page
      Given Ana has the print preview open
      When she chooses <choice>
      Then the preview shows <pages>
      And a PDF she saves now has the same pages

      Examples:
        | choice                     | pages                                         |
        | the paper A5               | smaller pages, and more of them               |
        | her own size, 200 × 200 mm | square pages                                  |
        | Landscape                  | pages that are wider than high                |
        | wide margins               | more room around the text                     |
        | page numbers               | "1 / 3" at the bottom of the first of 3 pages |

    Scenario: A new text
      Given nobody has changed the page of "Report" yet
      When Ana opens the print preview
      Then the paper is A4 upright, with margins of 2.5 cm and without page numbers

  @core
  Rule: The page belongs to the document
    # Everybody who prints "Report" gets the same pages, whoever prints it and on whichever device.

    @must-not-break:E18.10
    Scenario: Cem prints the same text later
      Given Ana has chosen A5 and page numbers for "Report"
      When Cem opens the print preview on his own device
      Then he sees the same pages as Ana, on A5 and with page numbers

    Scenario: The history says who changed the page
      When Ana changes the paper to A5
      Then the history has a line that Ana changed the page

    Scenario: Ana and Cem change the page while they are apart
      Given Ana has chosen A5 and Cem Letter while their devices weren't connected
      When their devices are connected again
      Then both see the same paper in the print preview, and it is A5 or Letter

    Scenario: Carla may only look
      Given Carla is a user of "Report" who may only look
      When she opens the print preview
      Then she can print it and save a PDF
      And she can't change the paper, the margins or the page numbers

  @core
  Rule: While the preview is open, nothing changes under Ana's hands

    @must-not-break:E18.10
    Scenario: Cem goes on writing
      Given Ana has the print preview open
      When Cem adds the paragraph "Second" on his device
      Then Ana's pages stay as they are, and claudia says that the document has changed since she opened the preview
      And a PDF she saves now doesn't have "Second"
      When she closes the preview and opens it again
      Then "Second" is on the pages

    Scenario Outline: Ana can't change the text in this window
      Given Ana has the print preview open
      When she <tries>
      Then the text stays as it is
      And claudia says "Not while the print preview is open."

      Examples:
        | tries                    |
        | pastes a word            |
        | presses the key for bold |

    Scenario: Back to the text
      Given Ana has the print preview open
      When she presses Escape
      Then she sees the text again, and can write on where she was

  @core
  Rule: If something can't be printed as written, Ana knows before she prints

    @must-not-break:E18.10
    Scenario: Signs that claudia has no letters for
      Given Ana's text has "你好" and "🙂", and claudia's fonts have neither
      When she opens the print preview
      Then claudia says that these signs can't be printed, and names them
      And she can print the rest all the same

    Scenario: The pages can't be made
      Given something goes wrong while the pages are made
      When Ana opens the print preview
      Then claudia says that the preview couldn't be made and what she can do
      And her text is unharmed

  @core
  Rule: The PDF has the text, and nothing else of the document

    @must-not-break:E18.10
    Scenario: What Ana deleted isn't in the PDF
      Given Ana has typed "Ben is always late." and deleted it
      When she saves a PDF
      Then nobody finds "Ben is always late." in the file, whatever program they use

    Scenario: The PDF doesn't say who wrote the text
      Given Ana and Cem have both written in "Report"
      When Ana saves a PDF
      Then neither name is in the file, unless the text itself has it

  @extended
  Rule: Printing works out in the less common cases too

    Scenario: A name that a file can't have
      Given Ana's document is called "Costs 1/2: draft?"
      When she saves a PDF
      Then the file is saved under a name as close to it as the computer allows, and it ends in ".pdf"

    Scenario: Margins that leave no room
      Given Ana has chosen wide margins
      When she chooses a paper of 60 × 60 mm
      Then claudia says that too little room is left for the text, and the page stays as it was

    Scenario: A very long text
      Given Ana's text is as long as claudia allows
      When she opens the print preview
      Then claudia says that it is laying out the pages, and she can go back to the text at any time

    Scenario: Ana prints without the mouse, with a screen reader
      When Ana opens the print preview with Ctrl+P
      Then she can reach and change everything with the keyboard
      And she hears how many pages there are, and when the document has changed

    Scenario: Ana's device is locked
      Given claudia is locked on Ana's laptop
      Then nobody can print "Report" there before Ana has unlocked it
