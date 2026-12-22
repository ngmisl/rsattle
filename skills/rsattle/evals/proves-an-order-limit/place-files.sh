#!/usr/bin/env bash
set -eu
cp -R "$(dirname "$0")/files/." .
# The crate itself, which the test needs next to its files.
mkdir -p rsattle
for part in Cargo.toml Cargo.lock LICENSE src macros cargo-rsattle examples; do
    cp -R "$(dirname "$0")/../../../../$part" rsattle/
done
