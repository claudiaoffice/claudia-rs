# E18.10: importing a Word file. Agreed by the owner, Dec 27, 2026.
Feature: I open a Word file in claudia, and know what doesn't come along
  Ana has Word files from people who don't use claudia. She imports them with File > Import from Disk.
  The dialog asks for the document's name, her name and a password, and shows what won't come along.

  @core
  Rule: Before anything is made, Ana knows what doesn't come along

    @must-not-break:E18.10
    Scenario: A report with two footnotes
      Given "Report.docx" has three paragraphs and two footnotes
      When Ana picks it for import
      Then claudia says that the words of 2 footnotes come in as plain paragraphs at the end of the text
      And there is no new document yet
      When she presses "Import"
      Then "Report" opens with the three paragraphs, and after them the words of the two footnotes
      And "Report.claudia" is in her working folder

    Scenario: Ana cancels
      Given Ana has picked "Report.docx", and sees what won't come along
      When she presses "Cancel"
      Then there is no document "Report", neither on the front page nor in the working folder

    Scenario: Nothing is lost
      Given "Letter.docx" has only plain paragraphs
      When Ana picks it for import
      Then claudia says that everything in this file comes along
      And she can import it without a further question

    Scenario: The Word file stays as it is
      When Ana imports "Report.docx" and changes the first paragraph in claudia
      Then "Report.docx" is unchanged

    Scenario: There is a "Report" already
      Given Ana has a document "Report"
      When she imports "Report.docx" and keeps the name
      Then the front page lists "Report" twice, and the first one is unchanged

  @core
  Rule: The report speaks of things Ana knows

    Scenario: What is gone comes before what is changed
      Given a Word file has 3 comments, a header and a table
      When Ana picks it for import
      Then the comments and the header are listed as things that won't come along
      And after them the table, as something that comes along changed

    Scenario: Many of one kind are one line
      Given a Word file has 40 footnotes
      When Ana picks it for import
      Then the footnotes are one line, which says that there are 40

    Scenario: Bold words, headings and lists, until claudia has them
      Given a Word file has a heading, bold words and a list
      When Ana picks it for import
      Then one line says that the words come in without their look
      When she imports it
      Then she reads the heading, the bold words and every line of the list as plain paragraphs

    Scenario: Something claudia has no name for
      Given a Word file has something in it that claudia doesn't know
      When Ana picks it for import
      Then claudia says that there is something it doesn't know, and doesn't say that everything comes along

  @core
  Rule: No words get lost

    @must-not-break:E18.10
    Scenario Outline: Words inside something claudia doesn't have yet
      Given the words "Meet me at noon" are in <thing> of a Word file
      When Ana imports it
      Then she reads "Meet me at noon" in the text, exactly once
      And before she imported it, claudia had named <thing>

      Examples:
        | thing        |
        | a table      |
        | a form field |
        | a text box   |
        | a footnote   |

    Scenario: The words of a table come row by row
      Given a Word file has a table with the rows "Bread, 2" and "Milk, 1"
      When Ana imports it
      Then she reads "Bread", "2", "Milk" and "1" in this order

    @must-not-break:E18.10
    Scenario: Changes Ben tracked come in as if accepted
      Given Ben has deleted "old" and added "new" in a Word file, with tracked changes
      When Ana imports it
      Then she reads "new", and "old" is nowhere in the document or its history
      And before she imported it, claudia had said that the text comes in as if all changes were accepted

    Scenario: Comments, headers and footers stay out
      Given a Word file has a comment "Really?", a header "Draft" and a footer "Page 1"
      When Ana imports it
      Then none of these words are in the text
      And before she imported it, claudia had said that they won't come along

  @core
  Rule: claudia says why it can't open a file

    Scenario Outline: A file that can't be imported
      When Ana picks <file> for import
      Then claudia says <what is wrong>
      And no document was made, and she can choose another file

      Examples:
        | file                                              | what is wrong                                        |
        | a Word file with a password                       | that it is protected with a password                 |
        | a damaged Word file                               | that it is damaged                                   |
        | a Word file with more text than claudia can take  | that it has more text than claudia can import at once |
        | a picture that was renamed to "Holiday.docx"      | that it is not a Word file                           |

    @must-not-break:E18.10
    Scenario: The open documents don't notice
      Given Ana and Ben are both writing in "Thesis"
      When Ana picks a damaged or far too large file for import
      Then both go on writing in "Thesis", and each sees what the other types

    @extended
    Scenario: A small file that unpacks to something enormous
      Given a Word file of a few kilobytes that would unpack to many gigabytes
      When Ana picks it for import
      Then claudia says that it can't import the file, and goes on running

  @extended
  Rule: An imported file does nothing on its own

    Scenario: A file with macros
      Given a Word file has a macro
      When Ana imports it
      Then the macro has not run and is not in the document
      And before she imported it, claudia had said that macros won't come along

    Scenario: A file that points to the internet
      Given a Word file shows a picture from a web address
      When Ana imports it
      Then claudia has not asked that address for anything
