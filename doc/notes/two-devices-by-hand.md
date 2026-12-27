# Two devices by hand

How to run the first P2P cut's scenario yourself (Taiga #1065): Ana and Ben, each with a device of their own, type in
one composes document, see each other, write on while apart and lose nothing when a device is killed. The scenarios
are `doc/specs/p2p-cut/two-devices.feature`; `tests/e2e/devices/two-devices/` runs them. This guide does by hand what
those tests do.

The connection between devices is unauthenticated and unencrypted, for development only (D3160): on a LAN, anyone who
reaches a device's listening port can read and change its documents. Use a network you trust, and data folders that
hold no documents of your own.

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

Each device has a data folder, a port for its browser windows and a port for other devices. Ana's device is the one
Ben's dials.

1. Start Ana's device alone:

   ```bash
   target/debug/claudia --data /tmp/claudia/ana --port 8765 --listen 127.0.0.1:8766 --web web/.output/public
   ```

2. Open <http://127.0.0.1:8765/?app=composes>, give any name for the document, `Ana` as the user and a password of at
   least 8 characters with a capital letter, a small letter and a digit, and create the document. Its id is the heading of the window, such as `6be3e01544e66a0e-1`.
   Write a line or two, wait two seconds, close the window and stop the device with Ctrl-C.
3. Give Ben's device the document, as a person copies a claudia file: copy the `.claudia` file in
   `/tmp/claudia/ana/Claudia`, called as you called the document, to `/tmp/claudia/ben/Claudia`. A device
   connects to other devices only for the documents it has when it starts, so do this before Ben's device starts.
4. Start Ana's device again (the line of step 1), then Ben's, which dials Ana's:

   ```bash
   target/debug/claudia --data /tmp/claudia/ben --port 8775 --listen 127.0.0.1:8776 --device 127.0.0.1:8766 --web web/.output/public
   ```

   Both logs say `connected to another device document=<id>` once they have met.
5. Open the document on each device: <http://127.0.0.1:8765/?app=composes&doc=<id>> and
   <http://127.0.0.1:8775/?app=composes&doc=<id>>, side by side, on both as `Ana` with her password: until others can be
   invited (Taiga #1214), she is the document's only user, and both windows name her. Each window talks only to its own
   device, and a device makes nothing in the document until somebody signed in on it.

On Windows, give folders such as `C:\claudia\ana`, and run the same lines in PowerShell with `target\debug\claudia.exe`.

## On a LAN

Run one device on each machine, each with its own browser. On Ana's machine, let other devices reach her device's port
by listening on every address; the program warns that others can reach it, which is what is wanted here:

```bash
target/debug/claudia --data ~/claudia-cut/ana --listen 0.0.0.0:8766 --web web/.output/public
```

Ben's device dials Ana's machine by its address on the LAN, such as `192.168.1.20`:

```bash
target/debug/claudia --data ~/claudia-cut/ben --device 192.168.1.20:8766 --web web/.output/public
```

Copy the document's file from Ana's machine to Ben's as in step 3 above, with both devices stopped. Each person opens
<http://127.0.0.1:8765/?app=composes&doc=<id>> on their own machine: the windows are served on 127.0.0.1 only. A
firewall must let TCP port 8766 through to Ana's machine.

## What to try

| To see                                         | Do                                                                                                                                                      |
| ---------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Each other's caret, held words and typing      | Type in one window and watch the other: the other's caret with their name, their held words marked, their letters as they type                         |
| A refusal in someone's held words              | While Ana types, Ben types a letter inside the words marked as hers: it never appears, and his window says "Ana is typing here"                       |
| The connection breaking and coming back        | On a LAN, switch off Ben's Wi-Fi or pull his cable for a few seconds, then put it back. On one machine, block the port for a while, as below            |
| Writing while apart                            | While the connection is broken, type in one window or in both; once it is back, what only one wrote arrives for both, and when both wrote each keeps theirs and is told |
| A device killed while its person types         | Type in Ana's window, then kill her device at once (`kill -9 <pid>` on Linux and macOS, End task in the Task Manager on Windows) and start it again with the same line: her window connects again by itself and her words are there, on both |

To break the connection on one machine, drop what goes to Ana's listening port, and take the rule out again to bring it
back. On Linux, as root:

```bash
iptables -I INPUT -p tcp --dport 8766 -j DROP   # break
iptables -D INPUT -p tcp --dport 8766 -j DROP   # back
```

On macOS and Windows, a rule of the system's firewall that drops TCP to that port does the same. The tests break it
with a relay of their own between the two devices instead (`tests/e2e/devices/harness/network.ts`), on every system
and without root.

A device counts itself apart when it has heard from no other device for a few seconds; only then does its window say
"Not connected to other devices", and what its person types from then on is kept apart until the devices meet again.
