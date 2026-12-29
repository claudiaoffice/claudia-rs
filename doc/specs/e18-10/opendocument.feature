# E18.10: importing and exporting OpenDocument texts (tasks 1234 and 1235). Agreed by the owner, Dec 29, 2026.
# Everything agreed in word-import.feature and word-export.feature holds for OpenDocument too, and is tested with .odt files
# as well. Here is what shows that it does, and what is different.
Feature: I open and save OpenDocument texts the same way as Word files
  Ben writes with LibreOffice, which saves OpenDocument texts (.odt). Ana opens them in claudia and gives hers back to him.
  She needn't know what kind of file it is: claudia says the same things in the same words.

  @core
  Rule: Ana learns the same as from a Word file

    @must-not-break:E18.10
    Scenario: A letter with two footnotes
      Given "Letter.odt", written in LibreOffice, has three paragraphs and two footnotes
      When Ana picks it for import
      Then claudia says that the words of 2 footnotes come in as plain paragraphs at the end of the text
      And there is no new document yet
      When she presses "Import"
      Then "Letter" opens with the three paragraphs, and after them the words of the two footnotes
      And "Letter.odt" is unchanged

    Scenario: A plain letter from LibreOffice
      Given "Letter.odt", written in LibreOffice, has only plain paragraphs
      When Ana picks it for import
      Then claudia says that everything in this file comes along

    @must-not-break:E18.10
    Scenario Outline: The same text as a Word file and as an OpenDocument text
      Given Ben has saved a text with <thing> from LibreOffice, once as a Word file and once as an OpenDocument text
      When Ana imports both
      Then claudia names <thing> in the same words both times
      And the words of both documents are the same

      Examples:
        | thing                          |
        | a heading, bold words, a list  |
        | a table                        |
        | a text box                     |
        | a comment, a header, a footer  |
        | a link                         |
        | a page number                  |

  @core
  Rule: Words that Ben took out stay out
    # An OpenDocument file keeps what was deleted with tracked changes, and earlier versions, as ordinary paragraphs.

    @must-not-break:E18.10
    Scenario: Changes Ben tracked in LibreOffice
      Given Ben has deleted "old" and added "new" in LibreOffice, with tracked changes
      When Ana imports the file
      Then she reads "new", and "old" is nowhere in the document or its history
      And before she imported it, claudia had said that the text comes in as if all changes were accepted

    Scenario: Ben has kept earlier versions in the file
      Given Ben has saved 2 earlier versions of the text in the same file, with File > Versions in LibreOffice
      When Ana imports the file
      Then she reads the text as Ben last saved it, and nothing of the earlier versions is in the document
      And before she imported it, claudia had said that 2 earlier versions won't come along

  @core
  Rule: claudia knows a file by what is in it

    Scenario: The file has the wrong ending
      Given Ben has renamed "Letter.odt" to "Letter.docx"
      When Ana picks "Letter.docx" for import
      Then she can import it like any OpenDocument text

    Scenario: A template
      Given "Letterhead.ott" is an OpenDocument template with the paragraph "Dear"
      When Ana imports it
      Then "Letterhead" opens as an ordinary text with the paragraph "Dear"

    Scenario Outline: A file that can't be imported
      When Ana picks <file> for import
      Then claudia says <what is wrong>
      And no document was made, and she can choose another file

      Examples:
        | file                                                | what is wrong                                               |
        | an OpenDocument text with a password                | that it is protected with a password                        |
        | a damaged OpenDocument text                         | that it is damaged                                          |
        | a picture that was renamed to "Holiday.odt"         | that it is not an OpenDocument file                         |
        | an OpenDocument table (.ods) or presentation (.odp) | that it can't import this kind of file, and which it can    |
        | an OpenDocument text saved as a flat file (.fodt)   | that it can't import this kind of file, and that .odt works |

  @core
  Rule: Ana can save her text as an OpenDocument text

    @must-not-break:E18.10
    Scenario: Ana exports a text for LibreOffice
      Given Ana has "Report" open, with the paragraphs "Dear Ben," and "Meet me at noon."
      When she chooses File > Export, picks OpenDocument and presses "Export"
      Then "Report.odt" is saved on her computer, and claudia says that everything in the text is in the file
      When Ben opens "Report.odt" in LibreOffice or Word
      Then he reads "Dear Ben," and "Meet me at noon." as two paragraphs

    Scenario: Word is offered first
      When Ana opens File > Export in a text
      Then Word is chosen, and OpenDocument and Markdown are in the list

    @must-not-break:E18.10
    Scenario: Nothing but the text is in the file
      Given Ana has typed "Ben is always late." and deleted it, and Cem has written in the text too
      When she exports it as an OpenDocument text
      Then neither "Ben is always late." nor the name of Ana or Cem is in the file

    Scenario Outline: Words that are easily damaged on the way
      Given Ana's text has <words>
      When she exports it as an OpenDocument text
      Then Ben reads <words> in LibreOffice as she wrote them

      Examples:
        | words                                         |
        | "Grüße, Žofie" and "你好"                      |
        | "🙂" and "👩‍👩‍👧"                                 |
        | "a < b & c > d"                               |
        | three spaces in a row, and one at the start   |
        | a tab                                         |
        | an empty paragraph between two others         |
        | a line that ends early within its paragraph   |

  @core
  Rule: What comes back is the same

    @must-not-break:E18.10
    Scenario: Ben sends the file back unchanged
      Given Ana has exported "Report" as an OpenDocument text
      When Ben sends the file back unchanged and Ana imports it
      Then claudia says that everything in the file comes along
      And the new document has the same paragraphs as "Report"

    Scenario: Ben corrects a word in LibreOffice
      Given Ana has exported "Report" as an OpenDocument text
      When Ben changes "noon" to "one" in LibreOffice, saves the file and sends it back
      And Ana imports it
      Then the new document has the paragraphs "Dear Ben," and "Meet me at one."

    Scenario: A Word file goes on as an OpenDocument text
      Given Ana has imported "Letter.docx", and everything in it came along
      When she exports the text as an OpenDocument text
      Then Ben reads the same paragraphs in LibreOffice as are in "Letter.docx"

  @extended
  Rule: An OpenDocument file does nothing on its own

    Scenario: A file with macros
      Given an OpenDocument text has a macro
      When Ana imports it
      Then the macro has not run and is not in the document
      And before she imported it, claudia had said that macros won't come along

    Scenario: A file that points to the internet
      Given an OpenDocument text shows a picture from a web address
      When Ana imports it
      Then claudia has not asked that address for anything

    Scenario: A small file that unpacks to something enormous
      Given an OpenDocument text of a few kilobytes would unpack to many gigabytes
      When Ana picks it for import
      Then claudia says that it can't import the file, and goes on running
