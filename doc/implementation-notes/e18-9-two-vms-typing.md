# E18.9 · Two VMs type in one document

Task #1106 of the first P2P cut, step 4, beside #1065: the owner's goal from the decisions talk (2026-12-18) that two
virtual machines, each running claudia, talk to each other after the cut. It runs on the two VMs of #1133
(`tests/vm/`), whose README is the setup note, and changes nothing in the program.

| Item | Where | What it is |
| --- | --- | --- |
| `two-vms.spec.ts` | `tests/e2e/devices/two-vms/` | The check: one test in steps, run on the host against the VMs' claudias |
| `Vms`, `VmDevice` | `tests/e2e/devices/harness/vms.ts` | The two VMs as the host reaches them: a tunnel to each page, and the cut and the mend |
| `WindowDevice` | `tests/e2e/devices/harness/fixtures.ts` | What a harness window needs of its device (name, author, page), so that a window opens on a VM's claudia too |
| `playwright.vms.config.ts` | `tests/e2e/devices/` | The check's runs, Firefox then Chromium; the harness's own config leaves `two-vms/` out |
| `vms.sh check` | `tests/vm/` | Runs the check from the host with Vagrant's SSH settings |
| A page port and an author per VM | `tests/vm/Vagrantfile`, `provision/system.sh` | A serves its page on 8765 as Ana's device, B on 8775 as Ben's |

## How it works

- **On the host, through tunnels.** The test drives a browser on the host, as the harness does, and opens a window on
  each VM's claudia through an SSH tunnel (`ssh -L`) with Vagrant's settings. claudia answers only a request whose
  `Host` and `Origin` are its own address, `127.0.0.1:<its port>` (#1195, D3101), so each tunnel listens on the host at
  the port its claudia serves on; that is why B now serves on 8775, as in `doc/notes/two-devices-by-hand.md`, and A
  stays on 8765. A port taken on the host ends the tunnel at once (`ExitOnForwardFailure`), and the test says so.
- **The network is the VMs' own.** The two claudias talk over the host-only network 192.168.56.0/24, each listening
  on its address there (`--listen`, D3160) and dialling the other's (`--device`). The test cuts and mends it with
  #1133's `network.sh`, in both VMs at once, over the same SSH settings: an nftables table that drops every packet,
  so that each claudia learns of the break only by the quiet of D3164.
- **What it checks** (#1106's description). Ana creates a document on A and writes two paragraphs; B is given its
  file with `copy-doc`, which restarts both claudias, and both windows open it. Both type at once in different
  paragraphs, and each window draws the other's words within a second and marks the other's held words. Each draws
  the other's caret with their name. Then the network is cut: within 5 s of the cut starting, both windows show the
  bar "Not connected to other devices…", say so in the indicator and draw no caret of the other. Ben types while
  apart; within 5 s of the mend starting, both bars are gone, both indicators say connected, both windows draw what
  Ben wrote and the other's caret, and neither shows a note that the other also wrote.
- **Not the first replica, yet.** The check was written to let B open the document by its id and get its first
  replica from A (#1062, D3190), so that nothing is copied. On the VMs that fails: after a first replica, with both
  devices dialling each other, typing on both at once never reaches the other. It is reproduced on one machine with
  the harness, and logged as #1202 (size 2). Until it is fixed the check copies the file, as #1065's fixture does;
  #1202 is done when the check uses the first replica again.
- **Authors.** A window names the other's author from the device's settings, so each VM's service now passes
  `--author-name` (Ana in A, Ben in B); before, the VMs' claudias had no author name.

## Assumptions

- The VMs keep their lock settings' defaults (idle time 5 s then, 2 s since D3118): the check sees held words while the idle time has not
  passed, and does not depend on the scenarios' 2 s.
- The check measures the 5 s from the moment it starts cutting or mending, which includes the SSH round trip to the
  VMs, so it is stricter than measuring from the moment the network breaks.
- Each run makes a new document in both VMs and leaves it there; the VMs are for trying things, not kept clean.
- The check runs by hand on a machine with the VMs, never in CI, like the VMs themselves (#1133). It uses a real
  network and real time on purpose, which coding standards §2 keeps out of the gate's tests.

## Bugs found

- #1202, size 2: after a first replica, with both devices dialling each other, typing on both at once never reaches
  the other. Not from this work; logged.

## What was run

On the owner's machine (Ubuntu 26.04, VirtualBox, Vagrant 2.4.9), two new VMs from `bento/ubuntu-26.04`:
`vms.sh check` passes in Firefox and in Chromium (about 25 s and 20 s). With the first replica instead of
`copy-doc` it fails at the typing step, in Firefox; the device harness reproduces that on one machine.
