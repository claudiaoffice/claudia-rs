# E18.12: claudia as a program of the GNOME desktop (Taiga #997). The scenarios follow D3320 to D3325, which the owner agreed to on 2026-12-30.
Feature: I use composes, computes and creates as programs of my GNOME desktop

  @core
  Rule: Claudia starts like any other program

    @must-not-break:E18.12
    Scenario: Ana writes a text
      Given Ana has started composes from GNOME's overview
      When she creates the text "Thesis" and types "Grüße, élève"
      Then the window's title names "Thesis"
      And the text shows "Grüße, élève"

    Scenario: What was written is there again
      Given Ana has typed "the end" in "Thesis" and closed the window at once
      When she quits claudia, starts composes again and opens "Thesis"
      Then the text ends with "the end"
      And the front page lists "Thesis" under the documents opened before

    Scenario: The same documents as in the browser
      Given Ana has written "Thesis" in the browser and stopped that claudia
      When she starts composes from GNOME's overview
      Then the front page lists "Thesis"

    Scenario: Another claudia is running already
      Given Ana has started claudia from a terminal
      When she starts composes from GNOME's overview
      Then a window says that another claudia is using her documents, and what she can do
      And the claudia in the terminal goes on

  @core
  Rule: Each app has its icon and its windows

    @must-not-break:E18.12
    Scenario: Three apps, one claudia
      Given Ana has composes open
      When she starts computes and creates from GNOME's overview
      Then GNOME's dash shows three icons, each with one window
      And each front page lists the documents of its own app

    Scenario: A second text beside the first
      Given Ana has "Thesis" open
      When she starts composes again
      Then a second window shows the front page of composes
      And "Thesis" stays open in the first

    Scenario: Slides arrive while Ana is in composes
      Given Ana has the front page of composes open
      When Ben sends her the slides "Pitch", and she accepts them and chooses "Open…"
      Then a window of creates opens for "Pitch"
      And the window of composes stays as it was

  @core
  Rule: The menus are GNOME's, and hold what the browser's hold

    @must-not-break:E18.12
    Scenario: The menus follow what Ana is doing
      Given Ana has "Thesis" open in the desktop client, and a copy of it in the browser of another computer
      When she opens each menu, first with the caret in the text and then with words selected
      Then both show the same entries, the same keys and the same ticks
      And the page in the desktop client shows no menu bar of its own

    Scenario: Copy and paste from the menu
      Given Ana has selected "élève" in "Thesis"
      When she chooses Edit ▸ Copy, sets the caret at the end and chooses Edit ▸ Paste
      Then "élève" is there twice
      And what she types next follows it

    Scenario: The menus speak Ana's language
      Given Ana has claudia in English
      When she chooses German as the app language
      Then the menus in the header bar are German at once
      And so is what claudia's own windows and notifications say from then on

    Scenario: Something that is not built yet
      Given Ana has "Thesis" open
      When she chooses an entry that this build can't do yet
      Then the window says that this is not in this build yet, and the text is unchanged

  @core
  Rule: Files are chosen and saved in GNOME's dialogs

    Scenario: Ana imports a Word file
      Given Ana is on the front page of composes
      When she chooses File ▸ Open ▸ Import from Disk…
      Then GNOME's file dialog opens and offers Word files and OpenDocument texts
      When she chooses "Letter.docx"
      Then claudia asks for the name and the password of the new text

    Scenario: Ana exports a text
      Given Ana has "Thesis" open
      When she exports it as a Word file
      Then GNOME's dialog asks where to save "Thesis.docx"
      When she chooses a folder
      Then the file is there, and claudia says where it was saved

    Scenario: Ana thinks better of it
      Given GNOME's dialog asks where to save "Thesis.docx"
      When she cancels
      Then no file is written, and nothing says that one was

    Scenario: Ana drops a file on the window
      Given Ana is on the front page of composes
      When she drags "Letter.odt" from the file manager onto the window
      Then claudia asks for the name and the password of the new text

  @core
  Rule: Claudia goes on running until I quit

    @must-not-break:E18.12
    Scenario: Ben gets what Ana wrote before she closed the window
      Given Ana and Ben share "Thesis", and Ben's laptop is off
      When Ana writes a paragraph and closes her last window
      Then a notification says that claudia goes on running, and offers to quit
      When Ben starts his claudia and opens "Thesis"
      Then he sees Ana's paragraph

    Scenario: Ana comes back
      Given Ana has closed her last window and claudia is running
      When she starts composes from GNOME's overview
      Then the front page of composes opens

    Scenario: Ana quits
      Given Ana has a window of composes and one of creates open
      When she chooses File ▸ Quit
      Then both windows close and claudia no longer runs
      And everything she typed is there at the next start

  @core
  Rule: Everybody can use it

    Scenario: Only with the keyboard
      Given Ana has "Thesis" open
      When she goes to the menus with the keyboard, chooses an entry and presses Escape
      Then the caret is in the text where it was, and what she types arrives there

    Scenario: With the screen reader
      Given Orca is running and Ana has "Thesis" open
      When she goes through a menu and then through a paragraph
      Then Orca reads each entry and whether it is ticked or greyed, and reads the paragraph

    Scenario: With an input method
      Given Ana has chosen a Japanese input method
      When she types "nihongo" and takes the first suggestion
      Then the text shows "日本語", once

  @extended
  Rule: Nothing goes wrong at the edges

    Scenario: After an update
      Given Ana has quit claudia, and a newer one has been installed
      When she starts it
      Then she sees the newer one's pages at the first start

    Scenario: A link in a text
      Given "Thesis" holds a link to a page on the web
      When Ana follows it
      Then it opens in her browser, and the window still shows "Thesis"

    Scenario: The core breaks down
      Given Ana has a window of composes and one of creates open
      When claudia's core ends by itself
      Then both windows say so and offer to start it again
      And what she had typed before is there afterwards

    Scenario: The page breaks down
      Given Ana has "Thesis" open
      When the process that shows the page ends
      Then the window says so and shows the front page again
      And the other windows go on

    Scenario: Ana logs out while claudia is running
      Given Ana has just typed in "Thesis"
      When she logs out of GNOME
      Then claudia ends by itself, and what she typed is there at the next start

    Scenario: A narrow window
      Given Ana has "Thesis" open
      When she makes the window too narrow for the row of menus
      Then one button holds all of them
