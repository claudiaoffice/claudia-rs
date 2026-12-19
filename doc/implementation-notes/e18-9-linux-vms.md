# E18.9 · Two Linux VMs with claudia, connected

Task #1133 of the first P2P cut, from the owner's answers A1–A20 in the talk on starting claudia (2026-12-19). It
builds, in `tests/vm/`, two VirtualBox VMs driven by Vagrant, each with a window showing the Xfce desktop and Firefox
on that VM's own claudia, the two claudias connected over a private network that a firewall rule cuts and mends. It
uses #1059's `--listen` and `--device` and changes nothing in the program. `tests/vm/README.md` says what to install
and how to use it, and is #1106's setup note.

| Item                   | Where                         | What it is                                                                     |
| ---------------------- | ----------------------------- | ------------------------------------------------------------------------------ |
| `vms.sh`               | `tests/vm/`                   | The one script: `up`, `rebuild`, `copy-doc`, `cut`, `mend`, `logs a\|b`, `down`, `destroy` |
| `Vagrantfile`          | `tests/vm/`                   | The VMs A (192.168.56.11) and B (192.168.56.12), Bento's Ubuntu box, a window each, the checkout shared read only |
| `provision/system.sh`  | `tests/vm/`                   | Once per VM: Xfce and LightDM logging in by itself, Firefox, Chrome, Node 22, rustup, the service `claudia` |
| `provision/build.sh`   | `tests/vm/`                   | At every `up` and `rebuild`: copies the checkout into the VM, builds, restarts claudia, starts the desktop |
| `provision/network.sh` | `tests/vm/`                   | In each VM: an nftables table that drops all traffic from and to the other VM, and its removal |
| The job `vm-scripts`   | `.github/workflows/gate.yml`  | ShellCheck over the four scripts                                               |

## How it works

- **One script, Vagrant underneath** (A4, A8). `vms.sh` sets `VAGRANT_CWD` to its folder and maps each verb to Vagrant
  or to a command run in a VM with `vagrant ssh -c`. The VMs are Ubuntu 26.04 (`bento/ubuntu-26.04`) unless
  `UBUNTU` names another release when they are made (A16).
- **A desktop with Firefox on claudia** (A3, A18, A20). LightDM logs the user `vagrant` into Xfce; an autostart entry
  waits until claudia answers on 127.0.0.1:8765 and opens Firefox there. Firefox comes from Mozilla's apt repository,
  as Ubuntu's is a snap; Chrome from Google's deb, which adds Google's package source; Firefox policies turn off its
  first-run page and default-browser question, and accept its Terms of Use (`SkipTermsOfUse`, the owner,
  2026-12-19), whose dialog would cover the page. The display manager starts at the end of the build, so the window does
  not open on a page that cannot load.
- **Each VM builds for itself** (A5). The checkout is shared read only at `/claudia-checkout`; `build.sh` copies it
  with rsync into `/home/vagrant/claudia-src`, leaving out `target/`, `node_modules/`, the web build's outputs, `.git`
  and `.claude`, and builds there: `cargo build --locked --bin claudia` with the pinned toolchain, then `npm ci` (only
  when `package-lock.json` changed since the last install, as `npm ci` empties `node_modules`) and `npm run build`.
  rsync deletes no excluded file, so the VM's own `target/` and `node_modules/` survive the next copy and a later
  build redoes only what changed. Nothing is written into the host's checkout.
- **claudia as a service** (A7, A8). The unit runs the debug build with `--data /home/vagrant/claudia-data`, `--web`,
  `--listen <own address>:8766` and `--device <other address>:8766`; it appends the standard output and error to
  `/var/log/claudia/claudia.log`, stops claudia with SIGINT so that every document closes, and starts again after a
  failure, as the private address can come up after the service.
- **`cut` and `mend`** (A7). `network.sh`, read from the shared checkout so that a changed rule needs no new VM, adds a
  table `inet claudia_cut` that drops every packet from and to the other VM's address, or deletes it. Dropping, not
  refusing, is what a broken network does: each end notices only by the quiet of D3164. The windows reach claudia on
  127.0.0.1 and `vagrant ssh` on the first adapter, so neither is cut.
- **`copy-doc`** (A6, A14). It copies `<data>/documents/<id>/document.jsonl` only (D3086) through the host, into a
  folder of the same id in B's data folder, with both claudias stopped: A so that no half-written line is copied, B so
  that it opens the document when it starts (D3091). It refuses when B has the document already, as B's replica may
  hold steps A's lacks. No test document is put in.

## Assumptions

- A debug build is enough for trying sync by hand, as the device harness uses one; it builds faster.
- 4 cores and 6 GB per VM: linking claudia and building the web build each take a few GB at once.
- `copy-doc` may stop A's claudia for a moment; nothing can be typed through a window yet (#1042).
- The VMs need no time sync or locale of their own; the box's defaults stand.

## What was run

On the owner's machine (Ubuntu 26.04, VirtualBox 7.2.6, Vagrant 2.4.9), with `bento/ubuntu-26.04` 202606.01.0.
The first `up` took about 35 minutes for both VMs; `rebuild` about 4 minutes (cargo had nothing to do, the web build
is redone every time); `copy-doc` under a minute; `cut` and `mend` about 30 and 10 seconds, most of it Vagrant
reading its SSH settings.

- `vms.sh up` from nothing: both VMs made, provisioned and built.
- In each VM: the service active, its log, the listeners (`ss -tln`), claudia's page over `curl`, Firefox's process
  and the VM's screen (`VBoxManage controlvm … screenshotpng`).
- A document put into A's data folder by hand, standing in for one created in a window (the seed `greeting`), then
  `vms.sh copy-doc`; the connection between the two (`ss -tn`), `vms.sh cut` and the logs' lines on the connection's
  end, `vms.sh mend` and the connection made again.

What was seen: in both VMs the service active, the log's `listening` and `listening for devices` lines at
192.168.56.1x:8766, and the screen showing Xfce logged in with Firefox on claudia's start page, Firefox's Terms of Use
dialog over it at the first start, before `SkipTermsOfUse` was set. After `copy-doc`, one `ESTAB` connection between
the two on port 8766, and the pair `Closed(Twice)`/`ClosedByOther(Twice)` in the logs. After `cut`, both logs said
`Closed(Quiet)` within a second of each other, about 3 s after the cut, while each page still answered on 127.0.0.1.
After `mend`, a new `ESTAB` connection and a new `Twice` pair within about a second.

## What could not be run

- The line `connected to another device` (#1059, added after the run) was not seen in the VMs; the README names it
  from the program's code.
- `SkipTermsOfUse` was added after the run; the VMs were not brought up again to see the dialog gone. The policy's
  name was checked in Firefox 162's own policy code.
- Typing in a window, and creating a document in one: #1042 is not built.
- The earlier releases (`UBUNTU=24.04`, `22.04`) were not brought up; nothing in the scripts depends on the release
  beyond the packages named.
- This machine registers two VirtualBox VMs whose files are gone, and Vagrant stops at them (README, "When something
  goes wrong"). The run used a VirtualBox home of its own (`VBOX_USER_HOME`), which lists only A and B.

## Not built here

- Seeing the windows: the script cannot tell that a window shows claudia's page; the owner looks.
- The Windows 11 VM (#1134).
