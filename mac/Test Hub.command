#!/bin/bash
# Double-click in the Finder to run the hub's tests on this Mac for both brands, as GitHub's Mac does (mac-tests.yml).
# Nothing of yours is changed; the folder is left set up as OpenStage Hub. Needs Apple's command line tools, Node.js and Rust.
cd "$(dirname "$0")/.." || exit 1
finish() { echo; read -n 1 -s -r -p "Press any key to close this window."; echo; exit "$1"; }
if ! xcode-select -p >/dev/null 2>&1; then
  echo "Apple's command line tools are not installed. A window will ask to install them: say Install, wait for it to finish, then double-click this again."
  xcode-select --install >/dev/null 2>&1
  finish 1
fi
command -v node >/dev/null 2>&1 || { echo "Node.js is not installed. Get the macOS installer from nodejs.org, then double-click this again."; finish 1; }
[ -x "$HOME/.cargo/bin/cargo" ] && export PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null 2>&1 || { echo "Rust is not installed. Get it from rustup.rs (it shows one line to paste in Terminal), then double-click this again."; finish 1; }
echo "The hub: run all the tests. The first time builds everything, which takes several minutes."
echo
failed=""
echo "Step 1 of 3: the page tests."
npm ci --no-audit --no-fund >/dev/null && npm test && npm run typecheck || failed="$failed pages"
for brand in prism openstage; do
  echo
  echo "Step $([ $brand = prism ] && echo 2 || echo 3) of 3: the program's tests, set up as the $brand brand."
  (node tools/apply-brand.mjs --brand "$brand" && npm run build && cd src-tauri && cargo test --locked) || failed="$failed $brand"
done
echo
if [ -n "$failed" ]; then
  echo "SOME TESTS FAILED:$failed. Copy the text above and send it to the AI assistant."
  finish 1
fi
echo "ALL GOOD. Every test passed on this Mac, for both brands."
finish 0
