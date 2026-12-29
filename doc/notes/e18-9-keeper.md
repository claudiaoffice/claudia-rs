# E18.9, step 2A: the keeper and the unlocked document

Dec 29, 2026 · agreed by the owner

`e18-9-architecture.md` splits the document host: a `DocumentKeeper` that is there whether or not somebody signed in, and
an `UnlockedDocument` that is there only while somebody has. This note says how, in the code as it is now. Everything
stays in the clear; sealing comes in step 4. A person notices nothing.

## Why it is more than moving code

Today a locked document already holds its whole replica: it unseals every step and applies it, letting everybody's
count. In step 4 it can't read a step any more. So whatever it does by reading must go, or wait for the unlock:

| What a locked document reads today | What it does from now on |
| --- | --- |
| A step's parents, to put it in order | Keeps it once the step before it *of the same opening* is here |
| Who wrote beside us, as devices first meet (D3226, D3218) | Keeps how the document stood; judged at the unlock |
| Which claims came with the file (D3228), or are others' as the last place goes (D3218) | The same |
| Whether a preview's claim still holds | Forgets a preview by its age only |
| The body of a presence or preview | Passes it on unread; read once unlocked |
| Name and time of the last change, for the list | Reads them from the file with a replica it drops again. Step 4 puts them on the cover |
| Whether the founder made the creating step (D3205) | Judged at the unlock, before anybody is let in |
| Whether the file holds the document its folder names | Still checked at opening, by the id of the file's first step |
| How many parents a step has (D3163) | Not known. One with too many is never delivered, and holds up only its own opening |
| Lock entries, encoded again to be passed on | Passed on as they came. The store learns to give one by its id |

## The parts

```text
DocumentHost<S>
├── keeper data        connections, buffer shares, acknowledgements, presence as it came, met, folder
└── document
    ├── Locked(Keeper<S>)
    └── Unlocked(UnlockedDocument<S>)
        ├── replica: Replica<Keeper<S>>     the keeper is the replica's store
        ├── waiting: WaitingSteps           kept, not delivered yet
        └── who signed in, sessions, windows' text, previews, history lines
```

- **`Keeper<S>`** wraps the store and is itself a `Store`. It counts what is kept: the step and the lock version vector.
  While the document is unlocked, the replica owns it, as a replica owns its store today (D3050). Locking takes it back
  out, and an unlock that fails gives it back with its error. So there is one owner at any time, and the document is
  always either locked or unlocked. The keeper also remembers that a write failed (D3093), which many places note by hand
  today.
- **What the keeper reads of a step** is one small type, `StepEnvelope`: its id and its last dot. In this step it is
  read by unsealing. In step 4 it comes from what stands in the clear, and the check of the opening's signature goes in
  the same place. Nothing else in the keeper may look inside; its module has no other way to unseal.

## A step comes in

1. The keeper reads the envelope. Here already: passed over.
2. The step before it in its opening is not here: it waits in memory in the connection's buffer share, as today (D3163).
   This is all that the buffer shares still hold.
3. Otherwise it is kept as it came, and goes to every other connection at once.
4. If unlocked: once its parents are delivered, it is delivered. If not, only its id waits; its bytes are read from the
   store when its turn comes.

Lock entries go the same way.

**The order of delivery follows from the file.** Whoever goes through the file from the start and delivers each step as
soon as it can be delivered, of several the first in the file, gets the same order as the device that was unlocked all
along. Opening and receiving use the same code for it. Each waiting step is found by the parent it lacks, not by going
through all of them. So marks like "the last step
when I went apart" (`ApartBranch::FromMain`) mean the same after a restart. This is the property the tests rest on.

**Asking anew.** A step whose parents are missing is asked for after 2 s, then after 4, 8, 16 and 32 s, and then no more
until a connection comes that is new. Today it is every 2 s without end, which a step with made-up parents could keep up.

## What counts kept and what counts delivered

| | Counts |
| --- | --- |
| *Have*, catch-up, passing on | kept |
| This device's acknowledgement, its fingerprint, its text and history | delivered |
| Which steps were here as devices met | kept, see below |

At a meeting, "was it here before?" is asked of the first *have*. A step can be kept in one meeting and delivered
in a later one, when what it follows comes. Then it is judged by the meeting that brought it.

## Meetings judged later

`met.toml` gets a list of the meetings with something left to judge. One entry holds:

- after which step in the file the meeting began, and with which it ended,
- the other side's first *have*,
- whether the last place had been removed, and whether typing was unfinished.

An entry is written before the first step it brings is kept, so that a crash loses nothing and a device that only comes
and goes leaves none. It goes once every step it brought is delivered and judged. That can be long after the unlock, as a
step may still wait for its parents. Locking the document writes the entries of the meetings going on.

Two lock version vectors are kept with it, each written once: from before the first connection, and from when the last
place was removed. From them the unlock knows which claims to let go, and leaves alone those that a later meeting brought.

The code that judges stays the code of today. One question needs care: whether a branch had been merged into main (D3218)
is asked as of the meeting's end, not as of the unlock.

## Unlocking and locking

- **Unlocking** opens the replica from the keeper, checks the founder, and then does what signing in does today. Reading
  a long document thus moves from opening it to signing in. It takes as long as before, once. The
  document host does nothing else meanwhile, as while it opens today, and what other devices send waits.
- **An opening begins with the unlock**, no longer with the document host, as D3196 gives it to one user. A document that
  is only passed on makes none. A new document is the exception: its id names its first opening (D3110), so that one is
  on the list as soon as its folder is made.
- **A crash while locked** must still be noticed. Otherwise a file that grew before the crash looks as if it had been
  replaced, and claims of people who still type are let go (D3228). So the document's folder keeps a mark from opening to
  a clean close, whoever is signed in.
- **Locking** ends the live session, closes the opening, drops the replica and keeps the connections, in
  the order in which closing does it today. If a write fails, the document closes instead. The command for it
  in the menu is step 5. Here it is used where somebody who is out makes way for somebody else, which today ends the
  whole document host. The tests use it everywhere.

## What changes for files and devices

- A file may hold a step before one it follows. This version sorts them; an older claudia would call such a file
  damaged. The format's number stays 3, as step 4 raises it anyway.
- Catch-up no longer promises that each step follows its parents. The peer protocol's version rises, so older devices
  are refused, as at every change so far.

## Two pull requests

| | What | Risk |
| --- | --- | --- |
| 1 | Kept and delivered apart: `Keeper`, `StepEnvelope`, `WaitingSteps`, the kernel delivers what is kept, and the list of meetings, as steps can wait across them. The replica is still always there | The order of steps; no meeting forgotten |
| 2 | A locked document has no replica: presence unread, claims let go later, openings, the crash mark, unlocking and locking | What is judged later must come out the same |

## How it is checked

- **Every test there is stays**, unchanged where it only sees what a device says and shows.
- **Same order** (property): any arrival order of steps and lock entries, any restarts: the live order is the order the
  file gives.
- **Same to others** (property): two devices get the same messages, one locked, one not. Both send the same, but for
  what the unlocked one makes itself.
- **Same afterwards** (property): of two devices with the same history, one is locked for any stretches of it. Once
  unlocked, text, history, notes on others' branches and claims let go are equal.
- **Crashes** at each write between keeping, judging and unlocking.
- **A test for each gap the second opinion found:** a crash while locked, a release kept before its claim, a step that
  waits across two meetings, a claim that comes after the last place was removed, a crash while a document is made, and an
  unlock that fails.
- **Time:** opening, unlocking and taking in 10,000 steps, before and after.

## Decisions it needs

| | Changes |
| --- | --- |
| Kept and delivered are two things | D3050, D3162, D3163 |
| A document's meetings are judged when it is unlocked | D3181, D3206, D3226, D3228 |
| An opening begins as somebody signs in | D3074, D3090 |

## Second opinion

Fable read the draft against the code and found seven gaps. They are closed above: the crash mark, one way of delivering
for opening and receiving (today's `Locks::replay` would lose a release that stands before its claim), entries that
outlive an unlock, the vector from when the last place went, the first opening of a new document, giving the keeper back
after a failed unlock, and where a meeting ends. It confirmed that the order in the file gives the order of delivery.
