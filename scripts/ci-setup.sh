#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum
# What a build machine needs besides the usual tools.
set -euo pipefail
node tools/pdfium.mjs
if [ "$(uname)" = Linux ]; then
  # The AppImage carries these so that recordings play.
  sudo apt-get install -y --no-install-recommends libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
    gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-libav gstreamer1.0-tools
fi
