# E18.15: text, tables and slides on one device (Taiga #1253). Agreed with the owner on 2026-12-29.
Feature: I create texts, tables and slides, and find and share them in the same way

  @core
  Rule: I choose what kind of document I create

    @must-not-break:E18.15
    Scenario: Ana creates slides
      Given Ana is on the front page
      When she chooses "Slides", enters the name "Pitch", her name and a password, and clicks "Create document"
      Then the window of creates opens and shows the name "Pitch"
      And its page says that slides are not in this build yet

    Scenario: Ana creates a table
      Given Ana is on the front page
      When she chooses "Table" and creates "Budget"
      Then the window of computes opens and shows the name "Budget"
      And its page says that tables are not in this build yet

    Scenario: The front page shows all three kinds
      Given Ana has created the text "Thesis", the table "Budget" and the slides "Pitch"
      When claudia is stopped and started again
      Then the front page lists all three, each with its kind
      And each opens in the window of its app

    @must-not-break:E18.15
    Scenario: A text from before is still a text
      Given Ana has a text "Diary" that an earlier claudia made, which kept no kind
      When she opens it
      Then it opens in composes with its words and its history

  @core
  Rule: What every document has works the same in all three

    Scenario Outline: The File menu of <kind>
      Given Ana has the <kind> "<name>" open
      When she opens the File menu
      Then it has the same entries as for a text
      And "Share…" and "Send Document…" open the same windows as for a text

      Examples:
        | kind   | name   |
        | table  | Budget |
        | slides | Pitch  |

    @must-not-break:E18.15
    Scenario: Ana sends slides to Ben
      Given Ana has invited Ben to the slides "Pitch"
      When she sends "Pitch" to Ben's laptop
      Then Ben is asked whether he takes the slides "Pitch"
      When he accepts and comes in with his code
      Then the window of creates opens on his laptop
      And Ana and Ben each see that the other is here

    Scenario: The history begins with who created it
      Given Ana has created the slides "Pitch"
      When Ben opens them on his laptop
      Then the history has one line, that Ana created the document

  @core
  Rule: What is not built yet is shown, and says so when used

    Scenario: Ana wants a new slide
      Given Ana has the slides "Pitch" open
      When she chooses "New Slide"
      Then the window says that this is not in this build yet
      And the history has no new line

  @extended
  Rule: Nothing goes wrong with what doesn't fit

    Scenario: Exporting slides
      Given Ana has the slides "Pitch" open
      When she chooses to export them
      Then the window says that this is not in this build yet, and no file is made

    Scenario: A kind that this claudia doesn't know
      Given a newer claudia has made a document of a kind that Ana's claudia doesn't know
      When Ana looks at the front page
      Then the document is listed without a kind
      When she opens it
      Then she is told that she needs a newer claudia, and the document is unchanged

    Scenario: Somebody opens the wrong kind of file
      Given Ana is on the front page
      When she chooses a PowerPoint file to import
      Then she is told that this claudia can't import it yet, and no document is made
