# Two Linux VMs with claudia

Two VirtualBox VMs, A and B, each with a window: the Xfce desktop, logged in by itself, and Firefox open on that VM's
own claudia. The two claudias are two devices, connected over a private network that `cut` and `mend` break and
restore (Taiga #1133). This is where sync between two computers is tried by hand, and where #1106's check runs: this
README is its setup note.

| VM | Address on the private network | claudia listens for devices at | serves its page at      | as the device of |
| -- | ------------------------------ | ------------------------------ | ----------------------- | ---------------- |
| A  | 192.168.56.11                  | 192.168.56.11:8766             | `http://127.0.0.1:8765` | Ana              |
| B  | 192.168.56.12                  | 192.168.56.12:8766             | `http://127.0.0.1:8775` | Ben              |

Each page is reachable from inside its VM only, or from the host through an SSH tunnel to the same port, as `check`
opens: claudia answers only a request for its own address (D3101), so the two pages are on ports of their own. Each
claudia keeps its documents in `/home/vagrant/claudia-data/Claudia`.

## What to install

- **VirtualBox** 7.x, from Ubuntu's archive or virtualbox.org, with its kernel modules loaded.
- **Vagrant** 2.4 or later. Ubuntu 26.04's archive has no `vagrant`: it comes from HashiCorp's apt repository, as
  their install page says. Vagrant is BSL-licensed; it is a tool on the developer's machine, not a dependency of
  claudia, so D3004's licence rules don't apply to it.
- About 4 CPU cores, 6 GB of memory and 15 GB of disk for each VM, and an internet connection: each VM downloads its
  packages, the Rust toolchain and the web build's packages.

Nothing else on the host: each VM installs its own Rust, Node 22, desktop and browsers. One pair runs at a time: the
VMs are named `claudia-a` and `claudia-b` in VirtualBox, whichever checkout made them.

## The verbs

From the top of the checkout:

```bash
tests/vm/vms.sh up
```

| Verb            | What it does                                                                                                       |
| --------------- | ------------------------------------------------------------------------------------------------------------------ |
| `up`            | Makes both VMs, or starts them, builds claudia and the web build in each, and starts claudia; each window opens on claudia's page |
| `rebuild`       | Builds both again from the checkout as it is now, and restarts claudia in both                                     |
| `copy-doc [ID]` | Copies a document from A to B and restarts claudia in B (and briefly in A); the id can be left out when A has one   |
| `cut`           | Drops all traffic between the two VMs; each window stays connected to its own claudia. A restart of a VM mends     |
| `mend`          | Lets the traffic through again                                                                                     |
| `logs a`, `logs b` | Follows claudia's log in A or in B; Ctrl-C ends it                                                              |
| `check [ARGS]`  | Runs #1106's check from the host (below); ARGS go to Playwright, such as `--project firefox` or `--headed`         |
| `down`          | Shuts both VMs down; `up` starts them again                                                                        |
| `destroy`       | Deletes both VMs and their disks                                                                                   |

**The first `up`** takes a while, about half an hour: it downloads the Ubuntu box, installs the desktop, Firefox,
Google Chrome, Rust and Node in each VM, and builds twice. Each VM's window shows a text console until its build is
done; then the desktop logs in by itself and Firefox opens on claudia. A later `up` starts the VMs, copies the checkout
again and builds only what changed.

**Another Ubuntu release:** the VMs run Ubuntu 26.04 (`bento/ubuntu-26.04`). `UBUNTU=24.04 tests/vm/vms.sh up` (or
`22.04`) makes them with an earlier release; it applies to VMs made from then on, so `destroy` first.

**Firefox's terms**: provisioning sets Firefox's `SkipTermsOfUse` policy (`/etc/firefox/policies/policies.json`),
which accepts Mozilla's Terms of Use for the VM's user, so their dialog does not cover claudia's page at the first
start (the owner, 2026-12-19). Firefox's `about:policies` shows it.

**Chrome** is installed beside Firefox: Applications menu, Internet, Google Chrome, then open the VM's page
(`http://127.0.0.1:8765` in A, `8775` in B). The window opens on that page with `?app=composes`: `app` picks the app
the start page creates documents in.

**Signing in by hand** (a locked screen, a terminal on the console): the user is `vagrant`, password `vagrant`, as
in every Vagrant box. The VMs are reachable only from this machine.

## How it works

- Vagrant (`Vagrantfile`) makes the two VMs from a Bento box, with a window each (`vb.gui`), a second adapter on
  VirtualBox's host-only network 192.168.56.0/24, and the checkout shared read only at `/claudia-checkout`.
- `provision/system.sh` runs once, when a VM is made: Xfce with LightDM logging `vagrant` in, Firefox from Mozilla's
  apt repository (Ubuntu's is a snap), Google Chrome from Google's deb, Node 22 from NodeSource, rustup, and the
  systemd service `claudia`.
- `provision/build.sh` runs at every `up` and at `rebuild`: it copies the checkout into `/home/vagrant/claudia-src`,
  leaving out build outputs and installed packages, builds `claudia` (debug, the pinned toolchain) and the web build
  there, and restarts the service. Nothing is built in the shared checkout, so the host's `target/` and
  `web/.output` and the other VM's are never touched.
- The service runs `claudia --data /home/vagrant/claudia-data --web …/web/.output/public --port <page port>
  --listen <own>:8766`, stops it with SIGINT so that every document closes cleanly, and appends its log to
  `/var/log/claudia/claudia.log`. claudia warns at start that others on the network can reach
  it, and that nothing is encrypted yet (D3212): here only the two VMs and this machine do.
- `cut` and `mend` run `provision/network.sh` in each VM: an nftables table of its own that drops every packet from
  and to the other VM, and its removal. The windows reach claudia on 127.0.0.1, and `vagrant ssh` comes in on the
  first adapter, so neither is cut.

## Trying sync

Two claudias that have never met have no connection. They become places of each other when one sends the other a document
and it is accepted; from then on they connect by themselves, also after a restart, for each document both have (D3212). No
test document is put in (the owner, 2026-12-19, A14).

1. `tests/vm/vms.sh up`, and wait for both windows to show claudia's page. Each shows its own address under "This place".
2. In A's window, give any name for the document, `Ana` as the user and a password of at least 8 characters with a
   capital letter, a small letter and a digit, and create the document. Write a line or
   two. Choose File ▸ Manage ▸ Send Document…, give B's address, `192.168.56.12`, and press Send.
3. B's window asks "claudia-a wants to send you …". Press Accept. In A's window choose File ▸ Manage ▸ Share…, invite `Ben` and
   note his one-time code. In B's, press Open…, then "I have a one-time code", and open the document as `Ben` with the code and a
   password he chooses.
4. The two claudias connect for that document: both logs say `connected to another device`. Type in one window and
   see it in the other.
5. `tests/vm/vms.sh cut`: within about 3 seconds both logs say the connection ended for want of traffic
   (`a connection to another device has ended ended=Closed(Quiet)` in the dialling one, `a connection another device
   opened has ended ended=Closed(Quiet)` in the other), and both windows keep working on their own replicas.
6. `tests/vm/vms.sh mend`: within about a second both logs say `connected to another device` again, and the devices
   catch up.

**Seeing the connections.** When the two devices meet and keep a connection for a document, both logs say
`connected to another device`, with the document's id (`document=`) and the other program's run (`program_run=`);
when it ends, `a connection to another device has ended` or `a connection another device opened has ended`, with
why (`ended=Closed(Quiet)` after a cut). Both devices dial each other for each document, and the second connection of
the two is closed (D3161), so each meeting also leaves `ended=Closed(Twice)` in one log and
`ended=ClosedByOther(Twice)` in the other; that is not a failure. The connection kept is also seen as an `ESTAB` line
between 192.168.56.11 and 192.168.56.12:8766 (or the other way round) in either VM:

```bash
cd tests/vm && vagrant ssh vm-a -c "ss -tn '( sport = :8766 or dport = :8766 )'"
```

## #1106's check

`tests/vm/vms.sh check` runs `tests/e2e/devices/two-vms/two-vms.spec.ts` on the host, in Firefox and then Chromium:
Ana creates a document in a window on A, invites Ben and sends it to B, both type at once and see each other's words, carets
and held words; then the network is cut, and both windows must say "Not connected to other devices" within 5 seconds;
Ben types while apart, the network is mended, and within 5 seconds both are connected again and draw what he wrote.
Each run takes under a minute and leaves its document in both VMs.

It needs VMs made with this checkout's `Vagrantfile`: B serves its page on 8775 since #1106, and since E18.14 the service names
neither the other device nor an author, which claudia no longer takes. Both are set when a VM is made, so older VMs need
`tests/vm/vms.sh destroy`, then `up`. It needs, on the host, Node 22 or later and Playwright's browsers, once, from
`tests/e2e/devices`:

```bash
npm ci && npx playwright install firefox chromium
```

The check opens an SSH tunnel from the host's ports 8765 and 8775 to each VM's page, so nothing else on the host may
listen on those ports, such as a claudia of the host's own. `tests/vm/vms.sh check --project firefox --headed` runs
it in one browser, with its windows shown.

## When something goes wrong

- **`VBoxManage: error: The object functionality is limited … E_ACCESSDENIED`** during `up` or `destroy`, on a
  `showvminfo` of a VM that is not A or B: VirtualBox lists a VM whose files are gone or unreadable as
  `<inaccessible>` (`VBoxManage list vms` shows it), and Vagrant stops at it. Bring its files back, or, if it is gone
  for good, remove it from VirtualBox's list (VirtualBox Manager, Remove, or `VBoxManage unregistervm <uuid>`).
- **VMs made before 2026-12-29** are `a` and `b` for Vagrant, which `vms.sh` no longer knows: it calls them `vm-a` and
  `vm-b`, because Vagrant took a name of one letter for the start of a machine's ID, and could mix the two up. Remove the old
  ones in VirtualBox Manager, then run `up`.
- **A window stays on a text console**: the build is still running, or failed; `up` printed why. A VM's first boot
  also waits about two minutes for its second network adapter (`systemd-networkd-wait-online`) before Vagrant reaches
  it.
- **The page does not load**: `tests/vm/vms.sh logs a` shows whether claudia started, and why it stopped.
