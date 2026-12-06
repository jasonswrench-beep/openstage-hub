# How OpenStage Hub and Prism Hub work

Both hubs are one program, built from this repository. Everything that makes it one hub or the other is in its folder in `brands/` (see "Two hubs, one program" at the end). The examples here are OpenStage Hub's; Prism Hub's are the same with its own names, addresses and key.

## The window

A native window (Tauri: a Rust shell with a TypeScript page) of about 470 by 720 pixels. The page cannot reach the network or the disk; its content security policy allows only the app's own channel, and everything it does goes through the commands in `src-tauri/src/commands.rs`, each of which acts only on what the signed catalog names.

## The catalog

The hub reads one small signed file instead of asking GitHub about each app: the repositories name their installers in different ways, and GitHub's unsigned lookup allows only 60 requests an hour per network, which a shared campus network can use up. Release downloads have no such limit.

- It lives on the release named `catalog` in the hub's own repository: `https://github.com/jasonswrench-beep/openstage-hub/releases/download/catalog/openstage-catalog.json`, with `openstage-catalog.json.sig` beside it (Prism Hub: `prism-hub`, `prism-catalog.json`).
- The signature is Ed25519 over the file's exact bytes. The public half of that hub's key is built into the program (`brands/<brand>/brand.json`, `catalogPublicKey`). Each hub has its own key, so neither trusts the other's catalog. A catalog that fails the check is ignored. A hub can also carry the public half of a second key that the owner keeps offline (`catalogBackupKey`), so that losing the first does not strand installed hubs.
- What the catalog may say is limited by the program, so a stolen catalog key alone cannot make the hub run someone else's file. Every app must be in a repository of the one owner named in `brand.json` (`allowedOwner`) and name the one signer named there (`expectedSigner`); a catalog that names any other is refused whole.
- A catalog older than the newest one published when the hub was built (`minimumCatalogDate`) is refused, even on a first run.
- Every address in it must be `https://github.com/<that app's repository>/releases/download/...`; every checksum, version, switch and file name is checked before it is used (`src-tauri/src/catalog.rs`).
- A catalog older than the one already on disk is refused, so an old signed catalog cannot be replayed to offer older installers.
- A catalog that needs a newer hub (`minimumHubVersion`, or a higher `format`) shows only the hub's update banner.
- Each app's icon is inside the signed catalog, as a `data:` address of an SVG or PNG picture of at most 32 KB, so it is never downloaded on its own and is there offline. The window shows it as an image, which can run nothing and load nothing. An app without one shows its round mark. Icons are decorative; the app's name is always text beside it.

[catalog.md](catalog.md) has the format.

## Installing and updating: six steps

`src-tauri/src/jobs.rs`:

1. Download the installer from the catalog's address into `%LOCALAPPDATA%\org.openstage.hub\downloads`. Only github.com and GitHub's release download hosts are accepted; each redirect is followed by hand and its host checked.
2. Check its SHA-256 against the catalog. A mismatch deletes the file and stops. From before the checksum until step 5 has started it, the file is held open so that no other program can change, move or replace it.
3. Check its code signature with Windows' own check (WinVerifyTrust, with revocation): valid, timestamped, and the certificate `brand.json` describes: the signer's name, parts of its full subject (`signerSubject`), the authority that issued it (`signerIssuers`) and the identity number that authority gave the signer (`signerIdentities`), which another person of the same name would not have. Anything else deletes the file and stops. None of this comes from the catalog.
4. If the app is running, ask the person to close it and wait. The hub never closes an app itself.
5. Run the installer with its quiet switch (from the catalog), which shows the installer's own progress bar rather than its pages. Over an app that is already installed, an installer that takes `/P` is also given `/UPDATE`: without it, one that finds the same version number in Windows (Reinstall, or one preview to the next) would run the old uninstaller first, which takes away the app's shortcuts and start-up entry and, in some apps, its settings. Installs are per user; an installer that asks for administrator rights is not run.
6. Read the installed version back from Windows' per-user installed apps list and confirm it, then delete the download.

Cancel works while downloading, checking or waiting; not while the installer itself runs.

### Update all and Install all

When any installed app has an update, a notice at the top says how many ("3 updates available, including the hub") with one **Update all** button (just **Update**, naming the app, when there is one). When two or more apps are not installed yet, **Install all** sits beside the Desktop heading; it first asks, naming the apps and how much they download in all, with "Not now" first.

Both do the apps one after another, each with the six steps above and its own progress in its row (`commands::start_all`). Apps open at the time go last, so the others are done while the person keeps working; each then waits to be closed, as an update on its own does. The rows waiting their turn say so and have no button. The notice shows which step is running ("Updating 2 of 4: OpenAssess") and a **Stop** button, which cancels the app being done (unless its installer is already running) and the rest. An app that fails does not stop the others: its row says why with Retry, and the status line ends with a sentence naming what was not done.

Update all updates the hub itself last, because that closes and restarts it, and only when every app worked; otherwise the hub's own Update button stays, so the person sees what went wrong first. It also does not start while any other job (a row's own install, download or uninstall) is still running, and once it has started no other job can. The batch runs in the hub, not the window, so closing the window to the tray does not stop it.

However they were started, only one installer or uninstaller runs at a time in the hub: another that is ready says "Waiting for another installer to finish" and can be cancelled. An app waiting its turn in a batch cannot be reinstalled or uninstalled until Stop is pressed, and one that is gone or already done when its turn comes is left as it is.

### Which apps are installed

An app is installed when Windows' per-user installed apps list has an entry with its `installedAs` name, or, when it has none, when its `programFile` is in the folder its installer puts it in for one person: `%LOCALAPPDATA%\<installedAs>`, or `%LOCALAPPDATA%\Programs\<installedAs>` for the installers that use that folder (`system::find_app`). The second case is an app whose entry in Windows' list has gone while the app is still there, for example after a trial copy was installed and removed under the same name; without it the hub would offer to install an app the person already has. Its version is then the one its program file carries (the first three numbers), its folder is that folder, and Uninstall uses the uninstaller directly in it, with the same checks. Reinstall or Update puts the entry back in Windows' list; for the installers that take `/P` the hub adds `/D=<that folder>`, because such an installer otherwise goes back to the folder it last recorded, which in this case is the removed trial copy's. The hub never looks on `PATH`, and nothing has to be installed separately for this to work.

### Which version is installed

Windows' installed apps list shows only the three numbers of an OpenStage app (0.2.0, not 0.2.0 alpha 4). The hub records the exact release it installs, and trusts that record only while Windows still lists the same three numbers. For an app installed before the hub, or updated by the app's own Check for updates, the hub knows only the three numbers: it shows "0.2.0 installed" and offers Update only when a release with higher numbers appears (Reinstall in the menu installs the newest one now).

## Add-ons: the GPU Voice Pack

An add-on is something other apps use rather than an app of its own. The one planned is the GPU Voice Pack (made in the PrismQDA repository), shared by PrismQDA, Prism Transcribe, OpenStage Studio and OpenStage Author, so both hubs list it. It comes in the catalog's own `addOns` list, which hubs before 1.0.2 do not read, and goes in only once its signed installer is released ([catalog.md](catalog.md)).

- **Shown only where it helps.** The hub asks Windows (DXGI, once per run) for the PCI vendor numbers of the computer's graphics adapters, and shows the add-on only on a computer with one of the graphics cards the pack is built for (the number the catalog names, `requiresGpuVendor`). Nothing about the computer leaves it; this is a local question, like reading the installed apps list.
- **Its own section.** Under Desktop, headed Add-ons, with the line the catalog gives saying what it is for. Install all never includes it (a large download nobody chose); Update all includes it once it is installed, and the update notice counts it.
- **Installed version.** Read from `version.json` in its folder under `%ProgramData%` (the folder name comes from the catalog and must be one plain name); the file's `version` is the whole release version, so it is compared exactly. No file, or one that is not a small JSON object with a version, means not installed. So does a folder or `version.json` that is not kept to the person, the system and the administrators: owned by someone else, or with permissions that let anyone else change it or add to it (a permission that applies only to things made in it later, such as CREATOR OWNER's, is not counted). Any account can make folders under `%ProgramData%` and, by default, add files to a folder there, so a file planted by another could otherwise show the pack as installed or hide an update.
- **Installing and updating.** The same six steps as an app: the catalog's address in its own repository's releases, its SHA-256, Windows' signature check by the brand's signer, no administrator rights. Step 4 waits while any app that uses it is open (`usedBy`, looked up in Windows' installed apps list) and names that app; the hub never closes one. Step 6 reads `version.json` back and confirms it.
- **No Open.** Its row has no Open button; the menu has What's new, Open install folder, Reinstall and Uninstall.
- **Uninstalling.** As an app: the uninstaller Windows' per-user list names, directly in its folder and signed, after a question saying the apps that use it and the person's documents stay where they are. Before it runs, the install folder Windows lists must be the pack's own folder under `%ProgramData%`, and that folder must be kept to the person, the system and the administrators, by the same test: a file another account put beside the signed uninstaller could run with it, and the signature check would not see it. Otherwise the hub says so and runs nothing.

What the pack's own installer must do, for the hub to accept it and to keep the shared folder safe. The security review checks its first release against this list.

1. Run without administrator rights.
2. Create `%ProgramData%\GPU Voice Pack` and lock its permissions (its DACL, not inherited from `%ProgramData%`) so that only the installing account, SYSTEM and the Administrators group can change it or add to it. Other accounts may read and run what is in it.
3. Refuse a folder that already exists and that another account owns or can change or add to, with a clear message saying so and what to do. Any account can create folders under `%ProgramData%`, so another could have made it first and planted files there that the apps, or the uninstaller, would load.
4. Handle files in use: use Windows' Restart Manager to find the programs holding the pack's files, or stop and name the program. The hub waits only for the apps it can see in this person's installed apps list, so it can miss an app open in another account's session.
5. Write `version.json` last, holding `{"version": "<the release's version>"}`, with the folder's permissions.
6. List itself in the per-user installed apps list under the catalog's `installedAs`, with that folder as its install location and its uninstaller directly in it, signed like the installer.

### Shared pieces live in one fixed folder under %ProgramData%

Pieces that several apps share are installed once for the computer, each in one fixed folder directly under `%ProgramData%` (found with Windows' known-folder call, not from the environment), and every app of both suites and both hubs look for it there and nowhere else:

| Piece | Folder | How an app or hub knows it is installed |
|---|---|---|
| GPU Voice Pack | `%ProgramData%\GPU Voice Pack` | `version.json` in the folder reads, and the folder and its files are kept to the person, the system and the administrators |
| Voice models (speech recognition, voice detection, speaker models, voices) | `%ProgramData%\Voice Models` | the model's own file is in the folder, kept the same way |

No app looks for a shared piece on `PATH`, in another app's install folder or in a folder of its own, and none asks the person to install something separately. Until an app's shared models move there, it also reads the folder it used before (`%LOCALAPPDATA%\OpenStage\shared-models\speech`), so nothing already downloaded is lost. An app that needs a runtime (Node.js, a speech engine, ffmpeg) ships it inside its own installer.

## Opening

Open runs the program file (from the catalog) in its install folder: the one Windows recorded, or the usual folder it was found in. It never waits on the network.

## Uninstalling

Runs the uninstaller Windows lists, without its questions (with the signed catalog's quiet uninstall switches; none are taken from Windows' list), after a confirmation saying the app's documents and projects stay where they are. Before it runs, the uninstaller must carry the same signature an installer must (without looking up revocation, so that uninstalling works offline and a revoked app can still be removed). Any program the person runs can change Windows' per-user list, so one that is not named like an uninstaller, directly in the app's own install folder and signed is not run: the hub says so and opens the app's folder. The hub then watches Windows' list until the app is gone.

Uninstalling the hub removes the hub, its start-up entry, its cached catalog and its download folder (`src-tauri/installer-hooks.nsh`). It never removes the apps.

## The hub's own updates

The catalog's `hub` entry names the hub's newest release. When it is newer and no app has an update, the window shows "A new version of the hub is ready" with an Update button; when apps have updates too, Update all does the hub last (above). The hub runs steps 1 to 3 on its own installer, starts it (with `/P`, `/R` and `/UPDATE`, which keeps the hub's settings and start-up entry) and closes; the installer shows its progress bar and starts the new hub. If that installer fails, the hub that was there stays installed and is opened from the Start menu. After the restart it says "The hub was updated to ..." once.

## The tray and Start with Windows

Off by default; the hub asks once, on first run, with "Not now" first. When Start with Windows is on, the hub starts with `--tray` from the per-user start-up entry (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`), with no window. Turning it on also turns on Keep running in the tray, which can then be changed on its own.

In the tray: left click opens the window; right click lists the installed apps (each opens directly), Check for updates, Settings and Quit. A dot on the icon means an update is ready, and each new version gets one Windows notification, never repeated.

Closing the window quits the hub unless the tray is on; then the window is closed fully (not hidden), so the hub uses little memory.

## When the network is used

- When the window opens, and when the person presses Check for updates: the catalog and its signature (two small files).
- While in the tray, once a day if that setting is on: the same two files. The thread wakes at most every six hours to look at the clock, because a computer that sleeps overnight does not count that time.
- When the person presses Install, Update, Reinstall or Other downloads: that one file.

Nothing else. No usage data, no list of installed apps and no identifier ever leaves the computer. Requests are made by Windows' own HTTPS code (WinHTTP) with no cookies.

## What is kept on disk

Under `%LOCALAPPDATA%\org.openstage.hub`: `settings.json` (settings, the exact release the hub installed for each app, which versions were already announced, when the catalog was last fetched), `catalog\` (the last good catalog and its signature, checked again every time they are read), and `downloads\` (emptied after every install and when the hub starts). Prism Hub's folder is `%LOCALAPPDATA%\org.prismopenresearch.hub`. (OpenStage Hub 1.0.1 also kept an `icons\` folder; 1.0.2 removes it when it starts.)

## On a Mac

The same program, built for Apple silicon Macs (macOS 11 or later) from the same code and brand folders, as a signed and notarized app in a disk image. What the person sees and every rule above about the catalog, its signature and what it may name are the same; what changes is how the hub talks to the computer (`src-tauri/src/mac/`).

- **Which apps it offers.** After the catalog's signature and floor checks, the hub keeps only each app's `mac` releases (`catalog::for_this_os`). An app with none goes under Coming soon, with its mark. Extras and add-ons are Windows only and are not listed. `hubMac` is the hub's own update.
- **Downloads.** Apple's own HTTPS code (NSURLSession), in a session that keeps no cookies, no cache and nothing else on disk. Every redirect comes back to the hub to be checked by hand, as on Windows.
- **Installing: the same six steps.** 1. Download the disk image into `~/Library/Application Support/org.openstage.hub/downloads`. 2. Check its SHA-256 against the catalog. 3. Open the image (read-only, not shown in the Finder) and check the app in it with Apple's own checks: `codesign` against a requirement that names the app's bundle identifier, a Developer ID certificate and the team in `brand.json` (`macTeamId`), none of which comes from the catalog; then Gatekeeper's assessment, which also needs Apple's notarization. 4. If the app is open, ask the person to close it and wait. 5. Copy the app beside where it goes, check the copy again, then swap it in with renames, so a failure leaves the old app as it was. 6. Read the bundle identifier and version back from the installed app's Info.plist and confirm them, then close the image and delete the download.
- **Where apps go.** Where the app already is; otherwise `/Applications` when the person can write there (most Macs), else `~/Applications`. No administrator password is ever asked for.
- **Which apps are installed.** An app is installed when `appName` is in `/Applications` or `~/Applications`, is a real folder (not a link) and its Info.plist has the catalog's bundle identifier. Its version is that Info.plist's short version.
- **Open and Show in Finder.** With the Mac's own `open`.
- **Uninstalling.** Move to Trash, after a question saying the app's documents stay where they are and the app can be put back from the Trash.
- **The hub's own update.** The new hub's image gets steps 1 to 3 with the hub's own identifier. Its app is copied beside the running hub and checked again; the running hub is renamed aside and the new one renamed into its place. A small helper waits for the hub to close, opens the new one and removes the old copy.
- **Open at login and the menu bar.** Open at login is a launch agent of the person's own (`~/Library/LaunchAgents/org.openstage.hub.plist`), which starts the hub with `--tray` in the menu bar; no administrator is needed. The settings say Open at login and Keep running in the menu bar.
- **What is kept on disk.** The same files, under `~/Library/Application Support/org.openstage.hub` (Prism Hub: `org.prismopenresearch.hub`).
- **The policy file.** In `/Library/Application Support/<the hub's name>/policy.json`, because nothing can be put inside a signed app ([policy.md](policy.md)).

The Mac hubs are built by `.github/workflows/mac.yml` on a GitHub Mac runner from a release tag. `.github/workflows/mac-tests.yml` runs the tests on a real Mac for every push to main, including one that opens a published app's disk image and checks its app exactly as the hub does.

## Development switches

A development build (not a release build) also reads:

- `HUB_CATALOG_DIR`: a folder holding a catalog and its signature, used instead of GitHub.
- `HUB_TEST_KEY`: a test key's public half, used instead of the built-in one.
- `--install <app id>`: runs the six install steps for one app, printing each stage, and stops.
- `--print-view`: prints what the window would show, after fetching the catalog, and stops.
- `--update-hub`: runs the hub's own update from a test catalog, printing each stage, and stops. `HUB_REAL_LOCALAPPDATA` is the local data folder its setup is given, when the trial itself keeps its data in another one.

Every build of the installer searches the programs it made for these names and stops if one has any (`tools/dev-switches.mjs`). The optimizer leaves no text of the `--` switches, so `npm test`, which the build runs first, also checks in the code that each switch is under `#[cfg(debug_assertions)]`. A new switch goes in that list; `npm test` fails until it does.

`tests/ui-preview.html` (with `npm run dev`, at `http://localhost:1430/tests/ui-preview.html`) runs the real window code against a stand-in for the Rust side, for looking at every row state and testing by keyboard and screen reader.

## Two hubs, one program

`brands/openstage` and `brands/prism` each hold one hub's `brand.json` (name, identifier, colours, repository, catalog file names, the public halves of its keys, the only owner, signer and certificate authority it accepts, the oldest catalog it accepts, the other hub's link), its icon and the program icons drawn from it (`app-icons`, by `tools/make-icons.mjs`), its list of apps (`apps.json`) with their icons, and the setup file names its tests check (`setup-names.json`).

Every script takes the brand as `--brand <folder>` or the `HUB_BRAND` setting; the `.bat` files pass it (Build, Run and Update for each hub, and one Make Hub Key.bat that asks which). Before a build, `tools/apply-brand.mjs` writes `src-tauri/tauri.conf.json` from `src-tauri/tauri.base.json` and the brand; that file is not in the repository. `src-tauri/build.rs` reads the same brand into the program and stops if `tauri.conf.json` was set up for the other one. The window gets its brand from Vite (`virtual:brand`, in `vite.config.ts`). Nothing else in the code names either hub, and both hubs share one version number.
