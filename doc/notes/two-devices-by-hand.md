# Two devices by hand

How to try it yourself: Ana and Ben, each with a claudia of their own. Ana sends Ben a document, he accepts, and from then on they
type in it together, write on while apart, and lose nothing when a claudia is killed. The scenarios are
`doc/specs/e18-14/sharing.feature` and `doc/specs/p2p-cut/two-devices.feature`; `tests/e2e/devices/two-devices/` runs them.

Nothing sent between devices is encrypted yet, and no device proves who it is (D3212): use a network you trust, and data folders
that hold no documents of your own.

## Build

From the top of the repository, once:

```bash
cargo build --bin claudia
(cd web && npm ci && npm run build)
```

The program is `target/debug/claudia` (`target\debug\claudia.exe` on Windows), the web build `web/.output/public`.

## The lock times of the scenarios

Each device reads `settings.toml` in its data folder, and writes it with the defaults when it is missing. To see a lock
end after 2 seconds without typing, as the scenarios do, write this file into each data folder before its first start:

```toml
format = 1
[locks]
idle = 2
longest = 10
radius = 3
```

## On one machine

Each claudia has a data folder, a port for its browser windows and a port for other devices. With `127.0.0.1` they are reached from
this computer only.

1. Start Ana's claudia, and Ben's in a second terminal:

   ```bash
   target/debug/claudia --data /tmp/claudia/ana --port 8765 --listen 127.0.0.1:8766
   ```

   ```bash
   target/debug/claudia --data /tmp/claudia/ben --port 8775 --listen 127.0.0.1:8776
   ```

   Both take this computer's name. To tell them apart, stop them with Ctrl-C, change `name` in `/tmp/claudia/ana/device.toml` and
   `/tmp/claudia/ben/device.toml` to "Ana's laptop" and "Ben's laptop", and start them again.
2. Open <http://127.0.0.1:8765/> and <http://127.0.0.1:8775/> side by side. Each front page shows its own name and address under
   "This place".
3. In Ana's, create the document "Thesis" as `Ana`, with a password of at least 8 characters with a capital letter, a
   small letter and a digit, and write a line or two.
4. Choose File ▸ Manage ▸ Send Document… (Ctrl+Shift+Alt+J), give Ben's address, `127.0.0.1:8776`, and press Send.
5. Ben's front page asks "Ana's laptop wants to send you Thesis". Press Accept. Ana's window says that he has accepted, and
   `Thesis.claudia` is in `/tmp/claudia/ben/Claudia`.
6. In Ana's window choose File ▸ Manage ▸ Share…, invite `Ben`, who may edit, and note the one-time code: it is shown this once.
7. Press Open… in Ben's, then "I have a one-time code", and open "Thesis" as `Ben` with the code and a password he chooses. Type in
   both. From then on he opens it with his password. A device makes nothing in the document until somebody signed in on it.

On Windows, give folders such as `C:\claudia\ana`, and run the same lines in PowerShell with `target\debug\claudia.exe`.

## On two computers

Start claudia on each, with nothing but a data folder of its own; it is reached on the network by itself:

```bash
target/debug/claudia --data ~/claudia-trial
```

Each person opens <http://127.0.0.1:8765/> on their own computer: the pages are served there only. Ben tells Ana the address his front
page shows, such as `192.168.1.23`, and it goes on as in step 3 above. The system may ask once whether claudia may be reached; a
firewall must let TCP port 8766 through. Two virtual machines with everything set up: `tests/vm/README.md`.

## What to try

| To see                                         | Do                                                                                                                                                      |
| ---------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Declining, and taking back                     | Send again: Ben declines, or Ana presses Don't send while his claudia asks                                                                              |
| Nobody there                                   | Send to an address where no claudia runs                                                                                                                |
| A code that got lost                           | Invite `Carla`, then press New code… beside her name: the first code no longer opens the document, and says so                                          |
| Only looking                                   | Invite `Carla`, who may only look, and open the document with her code on a third claudia: she can't type, and sees no history                           |
| A code used on two devices                     | Invite `Carla`, stop Ana's claudia, and use the code on two other claudias that have the file. Start Ana's again and open "Thesis": neither is in, both are told, and Ana's Share window offers a new code |
| What both have                                 | Click the other laptop under "Other places": only the common documents are listed, and both see the same ones                                         |
| Away and back                                  | Stop Ben's claudia, press Connect on Ana's page ("not reached"), start his again and press Connect                                                      |
| Another name, another address, removing        | The pencil beside the place; the one under "This place" renames one's own laptop, which the other sees                                                  |
| Removing the last place                        | Stop Ben's claudia, type in "Thesis" on Ana's laptop, and remove his: the bar "Not connected" goes, and what she typed stays                              |
| A different device                             | Stop Ben's claudia and start one with a new data folder at his address (`--listen 127.0.0.1:8776`): Ana's page says that a different device answers      |
| Finding each other again                       | Stop both claudias, start them again, and type in "Thesis" in one: it arrives in the other                                                               |
| Each other's caret, held words and typing      | Type in one window and watch the other: the other's caret with their name, their held words marked, their letters as they type                         |
| A refusal in someone's held words              | While Ana types, Ben types a letter inside the words marked as hers: it never appears, and his window says "Ana is typing here"                       |
| The connection breaking and coming back        | On a LAN, switch off Ben's Wi-Fi or pull his cable for a few seconds, then put it back. On one machine, block the port for a while, as below            |
| Writing while apart                            | While the connection is broken, type in one window or in both; once it is back, what only one wrote arrives for both, and when both wrote each keeps theirs and is told |
| A device killed while its person types         | Type in Ana's window, then kill her device at once (`kill -9 <pid>` on Linux and macOS, End task in the Task Manager on Windows) and start it again with the same line: her window connects again by itself and her words are there, on both |

To break the connection on one machine, drop what goes to the two ports for devices, as each claudia dials the other, and take the
rule out again to bring it back. On Linux, as root:

```bash
iptables -I INPUT -p tcp -m multiport --dports 8766,8776 -j DROP
```

```bash
iptables -D INPUT -p tcp -m multiport --dports 8766,8776 -j DROP
```

On macOS and Windows, a rule of the system's firewall that drops TCP to those ports does the same. The tests break it
with a relay of their own between the two devices instead (`tests/e2e/devices/harness/network.ts`), on every system
and without root.

A device counts itself apart when it has heard from no other device for a few seconds; only then does its window say
"Not connected to other devices", and what its person types from then on is kept apart until the devices meet again.
