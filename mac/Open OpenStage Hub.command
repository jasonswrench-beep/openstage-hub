#!/bin/bash
# Double-click in the Finder to start OpenStage Hub from this folder (the Mac version of "Run OpenStage Hub.bat").
# A development copy, with this Terminal window behind it. Needs Apple's command line tools, Node.js and Rust.
cd "$(dirname "$0")/.." || exit 1
BRAND=openstage
NAME="OpenStage Hub"
source mac/common.sh
