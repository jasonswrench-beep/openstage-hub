# Double-click scripts for a Mac

The Mac versions of the scripts you would run yourself on a Mac (the owner's choice 8a, 2026-12-06): start a hub from this
folder, and run the tests. Building the release `.dmg` is done by GitHub (`.github/workflows/mac.yml`), so there is no build
script here.

- **Open OpenStage Hub.command** and **Open Prism Hub.command** set the folder up as that brand and start a development copy
  with its Mac settings, as `Run OpenStage Hub.bat` and `Run Prism Hub.bat` do on Windows. Close the hub's window to finish.
  `common.sh` holds what the two share; it is not run on its own.
- **Test Hub.command** runs the page tests, then the program's tests for each brand, as GitHub's Mac does. It leaves the folder
  set up as OpenStage Hub.

Each needs Apple's command line tools (the script asks the Mac to install them), Node.js (nodejs.org) and Rust (rustup.rs),
and says what is missing. The first run takes several minutes.

If the Mac says a script "cannot be opened", Control-click it in the Finder, choose Open, then Open again. That happens when
the folder came from a downloaded ZIP; a folder fetched with git is not asked about.

Not yet run on a real Mac.
