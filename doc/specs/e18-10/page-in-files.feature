# E18.10: the page of a text in Word and OpenDocument files (task 1239). Agreed by the owner, Dec 30, 2026.
# It adds to word-export.feature, word-import.feature and opendocument.feature, which hold as they are.
# "The page" is what printing.feature lets Ana choose: paper, upright or landscape, margins, page numbers.
Feature: The page goes along when I export or import a text
  Ana has chosen A5 for her text. Ben opens the file in Word or LibreOffice, and there it is on A5 too.
  And when Ben sends her a text, it has the paper and the margins that he chose.

  @core
  Rule: Ben gets the page that Ana chose

    @must-not-break:E18.10
    Scenario Outline: Ana exports a text with a page of her own
      Given Ana has chosen <page> for "Report"
      When she exports it to Word and to OpenDocument
      Then claudia says both times that everything in the text is in the file
      And in LibreOffice both files have <page>

      Examples:
        | page                          |
        | A5                            |
        | A4 landscape                  |
        | paper of 200 × 200 mm         |
        | margins of 3.5 cm             |
        | page numbers, such as "1 / 3" |

    Scenario: Nobody has changed the page
      Given nobody has changed the page of "Report"
      When Ana exports it
      Then the file has A4 upright, with margins of 2.5 cm and without page numbers

    @must-not-break:E18.10
    Scenario: The file comes back unchanged
      Given Ana has exported "Report" on A5 with page numbers
      When Ben sends the file back unchanged and Ana imports it
      Then claudia says that everything in the file comes along
      And the new document is on A5 with page numbers

  @core
  Rule: Ana gets the page that Ben chose

    @must-not-break:E18.10
    Scenario: A letter on Letter paper
      Given Ben's file has Letter paper with margins of 2 cm at the sides and 3 cm at the top and bottom
      When Ana imports it
      Then claudia says nothing of the page before
      And the print preview of the new document shows Letter paper with these margins

    Scenario: Page numbers in the footer
      Given the footer of Ben's file has only the page number, at the right edge
      When Ana picks it for import
      Then claudia says that the page numbers will look different
      And the new document has page numbers, where claudia puts them

    Scenario: A footer with words
      Given the footer of Ben's file says "Draft, page 3"
      When Ana picks it for import
      Then claudia says of the footer what it says today
      And the new document has no page numbers

  @core
  Rule: If the page can't come along as it is, Ana knows before she imports

    Scenario: Pages of several kinds in one file
      Given Ben's file has pages upright, and a wide table on a landscape page in between
      When Ana picks it for import
      Then claudia says that all pages will be alike
      And the new document has the page that the text begins with

    Scenario: A page that claudia can't have
      Given Ben's file has margins that leave less than 1 cm for the text
      When Ana picks it for import
      Then claudia says that the page will be changed
      And the new document has A4 upright, with margins of 2.5 cm

    Scenario Outline: Things on the page that claudia doesn't have
      Given Ben's file has <thing>
      When Ana picks it for import
      Then claudia names it among what changes or won't come along

      Examples:
        | thing                      |
        | two columns                |
        | a border round the page    |
        | extra room for the binding |
