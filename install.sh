#!/bin/sh
# Installs Tetramorium for Linux on x86-64:
#
#     curl -fsSL https://terium.editiano.com/install.sh | sh
#
# It downloads a release from GitHub, compares its SHA-256, and puts the program `terium` into ~/.local/bin.
# It needs no root, and changes nothing else. To remove it, delete that file.
#
#     TERIUM_VERSION=0.7.0      another version
#     TERIUM_BIN=/some/folder   another folder

set -eu

fail() { echo "install.sh: $*" >&2; exit 1; }

# All of it is in a function, so nothing runs if the download of this script breaks off.
main() {
  version=${TERIUM_VERSION:-0.7.0}
  bin=${TERIUM_BIN:-${HOME:?}/.local/bin}
  name=terium-$version-x86_64-linux
  from=https://github.com/bllyanos/tetramorium-lang/releases/download/v$version

  [ "$(uname -s)" = Linux ] || fail "there is only a program for Linux yet, and this is $(uname -s)"
  case $(uname -m) in x86_64 | amd64) ;; *) fail "there is only a program for x86-64 yet, and this is $(uname -m). It can be built from source: https://github.com/bllyanos/tetramorium-lang" ;; esac
  for tool in tar gzip sha256sum mktemp; do command -v $tool >/dev/null || fail "it needs \`$tool\`"; done
  if command -v curl >/dev/null; then get() { curl -fsSL --proto '=https' -o "$2" "$1"; }
  elif command -v wget >/dev/null; then get() { wget -qO "$2" "$1"; }
  else fail "it needs \`curl\` or \`wget\`"; fi

  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  trap 'exit 1' INT TERM
  echo "Downloading Tetramorium $version"
  get "$from/$name.tar.gz" "$work/$name.tar.gz" || fail "cannot download $from/$name.tar.gz"
  get "$from/$name.tar.gz.sha256" "$work/sum" || fail "cannot download $from/$name.tar.gz.sha256"
  (cd "$work" && sha256sum -c sum >/dev/null 2>&1) || fail "the download is damaged: its SHA-256 is not the one that it should have"
  tar -xzf "$work/$name.tar.gz" -C "$work"
  "$work/$name/terium" version >/dev/null 2>&1 || fail "the program does not start here. It needs glibc 2.27 or newer, so it does not run on Alpine"

  mkdir -p "$bin"
  # Beside the old one first, as that may be running.
  cp "$work/$name/terium" "$bin/.terium.new"
  mv -f "$bin/.terium.new" "$bin/terium"
  echo "Installed $("$bin/terium" version) in $bin"

  case :$PATH: in
    *:"$bin":*) echo 'Try it: terium new hello && terium run hello' ;;
    *) printf '\n%s is not on your PATH. Add this line to the configuration of your shell, like ~/.bashrc or ~/.zshrc:\n\n    export PATH="%s:$PATH"\n' "$bin" "$bin" ;;
  esac
}

main
