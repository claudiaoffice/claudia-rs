#!/usr/bin/env bash
# Builds claudia and the web build, as the VM's user, in a copy of the shared checkout that is the VM's own, then
# restarts claudia on them and starts the desktop (Taiga #1133). Vagrant runs it at every `up` and at `vms.sh rebuild`;
# a later build redoes only what changed.
set -euo pipefail

readonly checkout=/claudia-checkout
readonly copy=$HOME/claudia-src

# The checkout without build outputs, installed packages and local state: the host's never reach the VM, and the
# VM's own, excluded too, outlive the copy (rsync deletes no excluded file).
copy_checkout() {
  rsync -a --delete \
    --exclude=/.git/ --exclude=/.claude/ --exclude=/.claudia/ --exclude=.venv/ \
    --exclude=/target/ --exclude=node_modules/ \
    --exclude=/web/.output/ --exclude=/web/.nuxt/ --exclude=/web/public/wasm/ \
    --exclude=/tests/vm/.vagrant/ \
    "$checkout/" "$copy/"
}

build_claudia() {
  # shellcheck source=/dev/null # written by rustup in the VM
  . "$HOME/.cargo/env"
  (cd "$copy" && cargo build --locked --bin claudia)
}

# npm ci empties node_modules first, so it runs only when the lock file changed since the last install.
build_web() {
  local stamp=$copy/web/node_modules/.claudia-installed-lock
  cd "$copy/web"
  if ! cmp -s package-lock.json "$stamp"; then
    npm ci --no-audit --no-fund
    cp package-lock.json "$stamp"
  fi
  npm run build
}

copy_checkout
build_claudia
build_web
sudo systemctl restart claudia.service
# Waits until here at the first `up`, so the window opens once claudia can answer it.
sudo systemctl start display-manager.service
