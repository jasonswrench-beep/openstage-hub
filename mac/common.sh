# Shared by the two Open ... Hub.command scripts, which set BRAND and NAME first. Not run on its own.
finish() { echo; read -n 1 -s -r -p "Press any key to close this window."; echo; exit "$1"; }
if ! xcode-select -p >/dev/null 2>&1; then
  echo "Apple's command line tools are not installed. A window will ask to install them: say Install, wait for it to finish, then double-click this again."
  xcode-select --install >/dev/null 2>&1
  finish 1
fi
command -v node >/dev/null 2>&1 || { echo "Node.js is not installed. Get the macOS installer from nodejs.org, then double-click this again."; finish 1; }
[ -x "$HOME/.cargo/bin/cargo" ] && export PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null 2>&1 || { echo "Rust is not installed. Get it from rustup.rs (it shows one line to paste in Terminal), then double-click this again."; finish 1; }
echo "This starts $NAME from this folder (a development copy). The first start takes a few minutes while it is built."
echo
[ -d node_modules ] || npm install --no-audit --no-fund || { echo; echo "THAT DID NOT WORK. Copy the text above and send it to the AI assistant."; finish 1; }
node tools/apply-brand.mjs --brand "$BRAND" || { echo; echo "THAT DID NOT WORK. Copy the text above and send it to the AI assistant."; finish 1; }
npm run tauri -- dev --config src-tauri/tauri.mac.conf.json
finish $?
