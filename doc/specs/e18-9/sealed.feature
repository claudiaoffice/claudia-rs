# E18.9: only the people I choose can read my document. Agreed by the owner, Dec 27, 2026.
Feature: Only the people I choose can read my document, wherever a copy of its file ends up
  Ana works on her laptop, Ben and Carla on theirs. The three laptops are places of each other.
  Ana has created the text "Thesis" with her name and a password, and typed "Hello world".
  Ben is a user of "Thesis" who may edit, Carla one who may only look.

  @core
  Rule: The file is encrypted (#1226)

    @must-not-break:E18.9
    Scenario: Someone finds the file
      When someone looks into a copy of "Thesis.claudia" without a password
      Then they find its title, description, keywords, app and times
      And they find neither "Hello world" nor the names "Ana", "Ben" and "Carla"

    Scenario: The words I was typing when claudia crashed
      Given Ana is typing "secret plan" when her claudia crashes
      When someone looks through claudia's files on her laptop
      Then they don't find "secret plan"
      And when Ana opens "Thesis" again with her password, "secret plan" is there

    Scenario: The document goes on opening as before
      When Ana stops claudia, starts it again and opens "Thesis" with her name and password
      Then she reads "Hello world" and sees its history

    Scenario: A document from before
      Given a document that was made before documents were encrypted
      When Ana tries to open it
      Then claudia says that an older version made it, and leaves the file as it is

    Scenario: Ana changes the description
      When Ana gives "Thesis" the description "For Professor Weber"
      Then the front pages of Ana, Ben and Carla show it

    @extended
    Scenario: The file was damaged or tampered with
      Given someone has changed what Ben wrote in a copy of "Thesis.claudia"
      When Ana opens that copy
      Then she doesn't see the changed words as Ben's

  @core
  Rule: I unlock once, and can lock again (#1227)

    @must-not-break:E18.9
    Scenario: The password is asked once
      Given Ana has opened "Thesis" with her password and closed it again
      When she opens it from the front page
      Then it opens without a password

    Scenario: Ana locks it
      Given Ana has "Thesis" open in two windows, and has just typed "Bye" in one
      When she chooses File, Lock
      Then "Thesis" is closed in both windows, and "Bye" is kept
      And opening it asks for name and password

    @must-not-break:E18.9
    Scenario: Changes arrive while it is locked
      Given "Thesis" is locked on Ana's laptop
      When Ben types "Hello Ana"
      Then Ana's front page shows that "Thesis" has just changed
      And when she unlocks it, she reads "Hello Ana"

    @extended
    Scenario: A locked laptop passes changes on
      Given Ben's and Carla's laptops are connected only to Ana's, where "Thesis" is locked
      When Ben types "Hello Carla"
      Then Carla reads "Hello Carla"

    Scenario: Ben opens it on Ana's laptop
      Given Ana has "Thesis" unlocked on her laptop
      When Ben tries to open it there
      Then claudia says that Ana has to lock it first
      And once she has, he can open it

  @core
  Rule: I can change my password, and a recovery key helps if I forget it (#1228)

    Scenario: The recovery key is shown once
      When Ana creates the text "Budget"
      Then claudia shows her a recovery key before the text
      And she can go on only once she confirms that she has stored it

    @must-not-break:E18.9
    Scenario: Ana forgot her password
      When Ana gives her name, the recovery key and a new password
      Then "Thesis" opens for her as its owner
      And from then on it opens with the new password and not with the old one

    Scenario: A new recovery key
      When Ana makes a new recovery key
      Then the old one no longer opens "Thesis"
      And the new one does

    @must-not-break:E18.9
    Scenario: Ben changes his password
      Given Ana has "Thesis" open
      When Ben changes his password
      Then "Thesis" opens with his new password on all his devices, and not with the old one
      And Ana still reads what he wrote before

    Scenario: A copy from before
      Given Ben has a copy of "Thesis.claudia" on a USB stick
      When he changes his password
      Then claudia has told him that such copies still open with the old one

    Scenario: Ben forgot his password
      When Ana makes a new code for Ben, and Ben opens "Thesis" with it and chooses a new password
      Then he is the same Ben as before in the history, and may edit
      And everyone in the document sees that he got a new code from Ana

    @extended
    Scenario: Ben's desktop was off when he changed his password
      Given Ben wrote "from my desktop" there while it was offline
      And he has changed his password on his laptop, and Ana's claudia has heard of it
      When his desktop is online again
      Then Ana doesn't get "from my desktop"
      And Ben's desktop asks for the new password, and says that these words didn't reach the others

    @extended
    Scenario: Two changes at once
      Given Ben's password was changed on two of his devices while they were offline
      When both have reached Ana's laptop
      Then his old password still opens "Thesis", and neither of the new ones does
      And claudia tells Ben

  @core
  Rule: Nobody can listen in between devices (#1229)

    @must-not-break:E18.9
    Scenario: Someone records the network
      Given someone records everything that is sent between Ana's and Ben's laptops
      When Ben types "Hello Ana"
      Then Ana reads it
      And the recording contains neither "Hello Ana" nor the title "Thesis"

    @must-not-break:E18.9
    Scenario: Another device pretends to be Ben's
      Given a device at the address of Ben's laptop says that it is Ben's laptop, but doesn't have its key
      When Ana's laptop connects to it
      Then it gets no document and isn't told which ones Ana has
      And Ana's front page says that a different device answers

    Scenario: A stranger connects
      When a device that Ana has never met connects to hers
      Then it learns the name and the id of her laptop, and nothing about her documents

    Scenario: Not to be reached at all
      Given Ana has turned off being reached in the settings file
      When another device tries to connect to hers
      Then nobody answers

  @core
  Rule: Someone who may only look gets only the current text (#1230)

    @must-not-break:E18.9
    Scenario: What was deleted stays with the editors
      Given Ana has typed "Ben is late again" into "Thesis" and deleted it
      When Carla opens "Thesis"
      Then she reads "Hello world"
      And with her password nobody finds "Ben is late again" in her file

    Scenario: Carla reads along
      Given Carla has "Thesis" open
      When Ana types "More to come"
      Then Carla reads it within half a minute

    Scenario: Nobody is there who can send her the text
      Given Carla has read "Hello world", and then Ana's and Ben's laptops are off
      When Carla opens "Thesis"
      Then she reads "Hello world", and claudia says from when that text is

    @extended
    Scenario: A wrong text for Carla
      Given a changed claudia on Ben's laptop has sent Carla a text that isn't the one in "Thesis"
      When Ana's laptop notices
      Then Carla gets the right text
      And Ana is told that the wrong one was made on Ben's device

  @core
  Rule: I change what someone may do, or remove them (#1231)

    @must-not-break:E18.9
    Scenario: Ana removes Ben
      When Ana removes Ben, and then types "Without Ben"
      Then Ben doesn't read "Without Ben", and nobody finds it with his password in any file
      And Ben is told that Ana has removed him
      And Carla reads "Without Ben"

    Scenario: Ben goes on in his copy
      Given Ana has removed Ben
      When Ben types "On my own" in his copy
      Then he keeps it, and neither Ana nor Carla gets it

    Scenario: What Ben wrote before stays
      Given Ben has typed "Hello Ana", and Ana has read it
      When Ana removes Ben
      Then "Hello Ana" stays in "Thesis", and the history says that Ben wrote it

    @must-not-break:E18.9
    Scenario: Ben had written something Ana didn't know of
      Given Dora may edit "Thesis" too
      And Ben typed "one more thing", which reached Dora's laptop but not Ana's
      When Ana removes Ben, and the others hear of it
      Then "one more thing" is gone from Dora's text, and all of them have the same text

    Scenario: Ben may only look from now on
      When Ana changes Ben from "edit" to "only look"
      Then Ben can no longer type, and sees neither history nor chat
      And he still reads what Ana types

    @extended
    Scenario: Ben may edit again
      Given Ana changed Ben to "only look" before "from my train" had left his laptop
      When Ana changes him back to "edit"
      Then Ben can type again, and all of them have the same text, without "from my train"

    Scenario: Carla may edit from now on
      When Ana changes Carla from "only look" to "edit"
      Then Carla sees the whole history, and can type

    @extended
    Scenario: Two changes that didn't know of each other
      Given Ana's laptop and desktop are offline
      And she has removed Ben on one and changed him to "only look" on the other
      When the two meet
      Then Ben is removed on both

    @extended
    Scenario: The others go on while Ana is away
      Given Ana has removed Ben on her laptop and let Dave in on her desktop, and the two haven't met
      And both changes have reached Carla, who may edit now, and then Ana's devices are off
      When Carla types "Hello Dave"
      Then Dave reads it, and Ben doesn't
