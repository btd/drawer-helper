#!/bin/sh
# Installs what a build with the window needs on Ubuntu.
set -eu
sudo apt-get update -q
sudo apt-get install -qy --no-install-recommends build-essential pkg-config libfontconfig-dev libxkbcommon-dev \
  libxkbcommon-x11-dev
