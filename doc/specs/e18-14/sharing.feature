# E18.14: devices find each other, documents can be shared. Agreed by the owner, Dec 26, 2026.
Feature: I share a document with the people I choose, and send it to their devices
  Ana works on her laptop, Ben on his. Both run claudia on the same network, and have never met.
  Ana has created the text "Thesis" with her name and a password, and typed "Hello world".

  @core
  Rule: A document opens only for its users

    @must-not-break:E18.14
    Scenario: Ana opens her own document
      When Ana opens "Thesis" with her name and password
      Then she reads "Hello world"

    Scenario: A wrong password doesn't open it
      When Ana opens "Thesis" with a wrong password
      Then it doesn't open, and claudia says that the name or password is not right

    Scenario: A wrong name looks the same
      When someone opens "Thesis" with the name "Carla", who is no user of it
      Then claudia says the same as for a wrong password

    @extended
    Scenario: Two people on one computer
      Given Ben is a user of "Thesis" too, and Ana has it open on her laptop
      When Ben tries to open "Thesis" on the same laptop with his name and password
      Then claudia says that Ana has opened it there
      And once claudia was started again, he can open it

  @core
  Rule: I invite someone with a one-time code

    @must-not-break:E18.14
    Scenario: Ben comes in with his code and chooses his own password
      Given Ana has invited Ben to "Thesis", who may edit, and has told him the code
      And "Thesis" is on Ben's laptop
      When Ben opens it with his name and the code, and chooses a password
      Then he reads "Hello world"
      And from then on "Thesis" opens for him with his name and password

    Scenario: The code works once
      Given Ben has opened "Thesis" with his code
      When someone uses Ben's code again
      Then it doesn't open, and claudia says that the code has already been used

    Scenario: A lost code is replaced
      Given Ana has invited Ben, who hasn't opened "Thesis" yet
      When Ana makes a new code for Ben
      Then the old code doesn't open "Thesis" on a device that has heard of the new one
      And the new one does

    Scenario: A name is taken only once
      Given Ben is a user of "Thesis"
      When Ana invites another "Ben"
      Then claudia says that there is already a Ben, and invites nobody

    @extended
    Scenario: The code was used on two devices that hadn't met
      Given Ben and a stranger have both opened "Thesis" with Ben's code, while Ana's laptop was off
      When both devices connect to Ana's laptop
      Then neither of them is a user of "Thesis"
      And Ana's Share window says that the code was used twice, and offers a new one
      And Ben is told so, and can copy what he had written

    @extended
    Scenario: What Ben writes counts once Ana's laptop has confirmed him
      Given Ben has come in with his code and typed "Hello Ana" while Ana's laptop was off
      When Ana's laptop is on again and she opens "Thesis"
      Then she reads "Hello Ana"

  @core
  Rule: What someone may do is what I chose

    Scenario: Ben may only look
      Given Ben is a user of "Thesis" who may only look
      When Ben opens it
      Then he reads "Hello world"
      And he can't type, and sees neither history nor chat

    Scenario: The Share window is honest
      When Ana opens the Share window of "Thesis"
      Then it says that the file itself isn't encrypted yet

  @core
  Rule: I send a document to another device, and its person decides

    @must-not-break:E18.14
    Scenario: Ben accepts
      Given Ben has told Ana the address on his front page
      When Ana sends "Thesis" to that address
      Then Ben's claudia shows "Ana's laptop wants to send you Thesis"
      When Ben accepts
      Then "Thesis.claudia" is in his working folder, with its text and history
      And Ana is told that Ben's laptop has accepted

    Scenario: Ben declines
      Given Ana has sent "Thesis" to Ben's laptop
      When Ben declines
      Then nothing is in his working folder
      And Ana is told that Ben's laptop has declined
      And neither laptop is a place on the other's front page

    Scenario: Nobody is there
      When Ana sends "Thesis" to an address where no claudia runs
      Then she is told that no claudia can be reached there

    Scenario: Ana takes it back
      Given Ana has sent "Thesis" to Ben's laptop, and Ben hasn't answered
      When Ana stops sending it
      Then Ben can't accept it any more, and is told so

    @extended
    Scenario: The question shows in every window
      Given Ben has two documents open, and Ana sends him "Thesis"
      When Ben accepts in one window
      Then the question is gone from the other too

  @core
  Rule: Devices I have met are my places

    @must-not-break:E18.14
    Scenario: What Ben writes reaches Ana by itself
      Given Ben has accepted "Thesis" and come in with his code, and Ana has had "Thesis" open since
      When both have stopped claudia, started it again and opened "Thesis", and Ben types "Hello Ana"
      Then Ana reads "Hello Ana" without doing anything
      And each laptop is a place on the other's front page, online

    Scenario: A new document always asks
      Given Ben's laptop is one of Ana's places
      When Ana sends "Budget" to it
      Then Ben is asked again

    Scenario: Neither sees what else the other has
      Given Ana also has the text "Diary", which she has not sent
      When Ben looks at Ana's laptop on his front page
      Then he sees "Thesis" and not "Diary"

    Scenario: Ben's laptop comes back
      Given Ben's laptop was off and Ana's front page shows it as not online
      When Ben starts claudia and Ana presses Connect
      Then it is shown as online

    Scenario: Ana gives the place a name of her own
      When Ana renames "Ben's laptop" to "Ben at home"
      Then her front page shows "Ben at home", also after a restart
      And Ben's own front page still shows his laptop's name

    Scenario: A different device answers
      Given Ben's laptop is one of Ana's places
      When another claudia answers at its address
      Then Ana's front page says that a different device answers, and sends nothing to it

    @extended
    Scenario: Ana removes the place
      Given only Ana's and Ben's laptops have "Thesis"
      When Ana removes Ben's laptop from her places
      Then "Thesis" stays on both laptops
      And what Ben writes no longer reaches Ana

    @must-not-break:E18.14
    Scenario: Ana goes on without the last place
      Given only Ana's and Ben's laptops have "Thesis"
      And Ana wrote in it while Ben's laptop was away
      When Ana removes Ben's laptop from her places
      Then her window no longer says that it is not connected
      And what she wrote is in "Thesis", and she writes on in it

    Scenario: They share it again, and both wrote meanwhile
      Given Ana removed Ben's laptop, and both wrote in "Thesis" since
      When Ana sends Ben "Thesis" again
      Then each keeps their own text and is told that the other wrote too

    @must-not-break:E18.14
    Scenario: Both removed the other, and both wrote
      Given Ana removed Ben's laptop and Ben removed hers, and both wrote in "Thesis" since
      When Ana sends Ben "Thesis" again
      Then both texts are together in "Thesis" on both laptops
      And both are told so

  @core
  Rule: I invite and send in one go

    @must-not-break:E18.14
    Scenario: Ana does it all from the Share window
      When Ana invites Ben and goes on to send him the document
      Then she still sees his code while she chooses his laptop
      And Ben can accept "Thesis", open it with the code, and write in it with Ana
