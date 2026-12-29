#!/usr/bin/env bash
# Two VirtualBox VMs, A and B, each running claudia with the Xfce desktop and Firefox open on it, the two claudias
# connected over a private network (Taiga #1133). README.md beside this script says what to install and what each
# verb does.
set -euo pipefail

VAGRANT_CWD=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
export VAGRANT_CWD

readonly address_a=192.168.56.11
readonly address_b=192.168.56.12
readonly data=/home/vagrant/claudia-data
# Where claudia keeps the documents when it is started with --data (D3222).
readonly working=$data/Claudia
readonly log=/var/log/claudia/claudia.log
# The checkout as each VM sees it, read only.
readonly checkout=/claudia-checkout

usage() {
  cat >&2 <<EOF
usage: vms.sh VERB

  up               make or start both VMs, build claudia in each, open each VM's window on its claudia
  rebuild          build again from the checkout as it is now, and restart claudia in both
  copy-doc [ID]    copy a document from A to B, restarting both; ID may be left out when A has one document
  cut              drop all traffic between the two VMs
  mend             let it through again
  logs a|b         follow claudia's log in A or B (Ctrl-C ends)
  check [ARGS]     run #1106's check from the host: windows on both claudias, typing, a cut and a mend; ARGS go to
                   Playwright, such as --project firefox or --headed
  down             shut both VMs down, keeping them
  destroy          delete both VMs

UBUNTU=24.04 (or 22.04) before up picks an earlier Ubuntu release than 26.04, for VMs made from then on.
EOF
  exit 2
}

# Files removed when the script ends: Vagrant's SSH settings, and the copy of a document on its way to B.
ssh_config=$(mktemp)
copied=$(mktemp)
trap 'rm -f "$ssh_config" "$copied"' EXIT

# Reads Vagrant's SSH settings of the VMs named that are not read yet, all in one call, as each takes seconds.
read_ssh_settings() {
  local missing=() vm
  for vm in "$@"; do
    grep -qx "Host $vm" "$ssh_config" || missing+=("$vm")
  done
  if [[ ${#missing[@]} -gt 0 ]]; then
    vagrant ssh-config "${missing[@]}" >>"$ssh_config"
  fi
}

# Runs the shell command $2 in the VM $1, passing on this script's standard input and output; further arguments go to
# ssh. Plain ssh with Vagrant's settings: `vagrant ssh` takes seconds each time, which would cut one VM long before the
# other.
in_vm() {
  local vm=$1 command=$2
  shift 2
  read_ssh_settings "$vm"
  ssh -F "$ssh_config" -o LogLevel=error "$@" "$vm" "$command"
}

cut() {
  read_ssh_settings vm-a vm-b
  in_vm vm-a "sudo bash $checkout/tests/vm/provision/network.sh cut $address_b"
  in_vm vm-b "sudo bash $checkout/tests/vm/provision/network.sh cut $address_a"
}

mend() {
  read_ssh_settings vm-a vm-b
  in_vm vm-a "sudo bash $checkout/tests/vm/provision/network.sh mend"
  in_vm vm-b "sudo bash $checkout/tests/vm/provision/network.sh mend"
}

logs() {
  case ${1:-} in
    # A terminal, so that Ctrl-C ends the tail in the VM as well.
    a | b) in_vm "vm-$1" "tail -n 100 -F $log" -t ;;
    *) usage ;;
  esac
}

# The documents of VM $1, one a line: the id, a tab, and the name of the claudia file in the working folder. A document's
# id is its first step's (D3110), which stands after the lines on its people (E18.14).
documents_of() {
  in_vm "$1" "cd $working 2>/dev/null || exit 0
    for file in *.claudia; do
      [ -f \"\$file\" ] || continue
      id=\$(sed -nE '/^\{\"t\":\"step\",\"id\":\{\"o\":\"([0-9a-f]{16})\",\"n\":([0-9]+)\}.*/{s//\1-\2/p;q}' \"\$file\")
      [ -z \"\$id\" ] || printf '%s\t%s\n' \"\$id\" \"\$file\"
    done"
}

# The document to copy: $1 if given, else A's one document.
document_to_copy() {
  if [[ -n ${1:-} ]]; then
    echo "$1"
    return
  fi
  local ids count
  ids=$(documents_of vm-a | command cut -f1)
  count=$(grep -c . <<<"$ids" || true)
  case $count in
    0) echo "A has no document yet: create one in A's window first" >&2 ;;
    1) echo "$ids"; return ;;
    *) printf 'A has several documents; name one:\n%s\n' "$ids" >&2 ;;
  esac
  exit 1
}

# Starts claudia in both VMs again; at the end of copy-doc, whether it copied or failed on the way.
start_claudias() {
  in_vm vm-a "sudo systemctl start claudia.service" || true
  in_vm vm-b "sudo systemctl start claudia.service" || true
}

# Copies the document's file (D3220) into B's working folder, under the same name. Both claudias are stopped meanwhile:
# A so that the copy has no half-written line, B so that it opens the document when it starts (D3091). B's file is
# written under another name and renamed, so that a copy cut short leaves no document behind.
copy_doc() {
  local id name to there
  id=$(document_to_copy "${1:-}")
  name=$(documents_of vm-a | awk -F '\t' -v id="$id" '$1 == id { print $2; exit }')
  if [[ -z $name ]]; then
    echo "A has no document $id" >&2
    exit 1
  fi
  # A name may hold spaces and quotes: quoted for the VM's shell.
  to=$(printf '%q' "$working/$name")
  # B's replica may hold steps that A's has not: it is never overwritten.
  # Asked first, on its own: when B cannot be asked, nothing is copied.
  there=$(documents_of vm-b | command cut -f1)
  if grep -qxF -- "$id" <<<"$there" || in_vm vm-b "test -e $to"; then
    echo "B has document $id, or a file of that name, already; it is left as it is" >&2
    exit 1
  fi
  read_ssh_settings vm-a vm-b
  trap 'start_claudias; rm -f "$ssh_config" "$copied"' EXIT
  in_vm vm-b "sudo systemctl stop claudia.service"
  in_vm vm-a "sudo systemctl stop claudia.service"
  in_vm vm-a "cat $to" >"$copied"
  in_vm vm-b "mkdir -p $working && cat >$working/.copied-document && mv $working/.copied-document $to" <"$copied"
  echo "copied document $id from A to B; claudia starts again in both"
}

# Runs Taiga #1106's check (tests/e2e/devices/two-vms/) from the host, which reaches each VM's claudia through an SSH
# tunnel with Vagrant's settings, and cuts and mends the network itself. Further arguments go to Playwright.
check() {
  read_ssh_settings vm-a vm-b
  local harness
  harness=$(cd "$VAGRANT_CWD/../e2e/devices" && pwd)
  if [[ ! -d $harness/node_modules ]]; then
    (cd "$harness" && npm ci --no-audit --no-fund)
  fi
  (cd "$harness" && CLAUDIA_VMS_SSH_CONFIG=$ssh_config npx playwright test --config playwright.vms.config.ts "$@")
}

main() {
  local verb=${1:-}
  [[ $# -gt 0 ]] && shift
  case $verb in
    up) vagrant up ;;
    rebuild) vagrant provision --provision-with build ;;
    copy-doc) copy_doc "$@" ;;
    cut) cut ;;
    mend) mend ;;
    logs) logs "$@" ;;
    check) check "$@" ;;
    down) vagrant halt ;;
    destroy) vagrant destroy --force ;;
    *) usage ;;
  esac
}

main "$@"
