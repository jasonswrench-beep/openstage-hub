# Testing to do

Checks only a person can do, on a real Windows account. Tick each one off with the date and what you saw.

OpenStage Hub and Prism Hub are now one program built from this repository with two brand folders (`brands/openstage`, `brands/prism`), so a behaviour check done on one hub holds for the other. Checks that depend on the brand (the name, the icon, the apps, the installers) are listed for each.

## Checked by the build agent

On 2026-11-15 (no need to repeat unless something changes):

- Windows' signature check reads "Jason Wrench" and a timestamp on the installed OpenExplainer, and refuses an unsigned file (`cargo test -- --ignored`).
- The installed apps list finds OpenStage Author, Recorder, OpenAssess, OpenExplainer, Capture Express and Guide on the owner's PC.
- A real release file is downloaded through GitHub's redirect; an address outside GitHub is refused.
- A catalog signed with a test key is read; the same catalog with one changed byte is refused, and the one already on disk is kept; a hub with no key built in trusts nothing.
- The installer is 3.09 MB (target 8 MB). The tray-only hub is ready in 0.35 s and uses 3 MB private memory, 16 MB working set (target 30 MB). With the window open: 104 MB private memory across the web view's processes (target 120 MB).
- In a browser, with a stand-in for the Rust side (`tests/ui-preview.html`): every row state, the menus and Settings by keyboard alone (Escape returns focus to the button that opened them), announcements for each stage and for a failure, light and dark, and text at 200 percent with no sideways scrolling.

On 2026-11-16, after the two hubs became one codebase (version 1.0.2, not released):

- `npm test` (9 tests, covering both brands' app lists, icons and brand files) and `npm run typecheck` pass.
- Built as OpenStage Hub and as Prism Hub, `cargo test` passes 21 tests each. Building one brand with `tauri.conf.json` set up for the other stops with a plain message.
- The window, built for each brand, shows that hub's name, icon and accent colour, and every app's own icon carried in the catalog (Prism Hub's three SVGs, OpenStage Hub's PNGs). Package Doctor and Rehearse show under Coming soon with their round marks. A pretend install that fails shows its sentence and Retry.
- PrismQDA already takes its statistics from the shared core at the tag `prismqda-stats-v1.0.0` and has no copy of its own (nothing to change this round).

On 2026-11-17, Update all and Install all (not released; comes with 1.0.2):

- `npm test` (12 tests) and `npm run typecheck` pass; built as each hub, `cargo test` passes 24 tests (the order Update all takes, which apps Install all takes, and the sentence at the end).
- In a browser with the stand-in, for both hubs: Update all does the closed app first and the open one last, the waiting rows say "waiting its turn", Stop leaves the rest offered, a failure does not stop the others, and the hub goes last when the catalog offers one. Install all asks first, "Not now" has the focus, and Escape returns it to the button. By keyboard alone; the focus moves to Stop, and to the Desktop heading when the notice goes. Light, dark, and half the window's width (200 percent) with nothing scrolling sideways.

On 2026-11-24, the fixes from the security review of 2026-11-17 (not released; come with 1.0.2):

- `npm test` (14 tests) passes; `cargo test` passes 37 tests for each hub (after the recheck of 2026-11-25: one installer at a time, the hub never updating itself during another job, and an uninstaller only from the app's own folder with the catalog's switches). With the real published catalogs and keys, both hubs read them as before (9 OpenStage apps, 5 Prism apps). Copies signed with a test key that name another owner, another signer or an older date are refused by both.
- All twelve suite uninstallers on your PC are validly signed, timestamped, with one and the same subject, issued by a "Microsoft ID Verified CS" authority; on 2026-11-25 the hub's own new check was run on each of the twelve and on OpenExplainer's program, and all passed (they were read, not run).
- The key tools were tried on throwaway keys in a copy of the repository, never on the hub keys.

- On 2026-11-25 the signer's verified identity number was pinned too (your choice): `cargo test` 37 for each hub, `npm test` 15. All twelve suite uninstallers installed on your PC pass, and so does the newest setup of every app and of both hubs on GitHub (16 downloaded again and checked by the catalog script's dry runs).

- On 2026-11-25 you ran the hub's self-update trial on your own hub (the published 1.0.1 setup taken as newer, started by the new code with `/P /R /UPDATE`), with the hub closed and with it open: the setup ran, the hub started again by itself, and its version, settings, installed-app records and shortcuts were kept. Not shown by it: that a Start with Windows entry is kept (it was off), an update to a higher number, or 1.0.2's own installer.
- All twelve `/P` apps are built with the same installer maker. In the eight whose generated installer script is on your PC, `/UPDATE` is read and skips the old uninstaller; the other four (Author, OpenAssess, PrismQDA, PrismStatistics) have no template of their own.

- On 2026-11-25 the build was given a search for development switches. Tried on two optimized programs made from this code: the ordinary one has none; one built with debug assertions on is stopped (it names the three `HUB_` switches). The published 1.0.1 setup's programs have none. The build also runs the tests first and stops if one fails. Not tried: a whole signed build, which waits for the release tag.

- On 2026-11-28 you checked the hub's own update in the browser preview (`tests/ui-preview.html?hub-update`, as OpenStage Hub, with the stand-in for the Rust side, so nothing was downloaded or installed). The notice reads "3 updates available, including the hub." with Update all. Tab goes to the gear, then to Update all, with a visible outline. Update all did Capture Express, then OpenStage Author (marked open) last of the apps, then the hub, ending with "Updating the hub. It restarts by itself." Stop part way left the hub not updated and still offered. At 200 percent the notice and its button fit. Not shown by it: the real hub closing, its setup's progress bar and the restart; "The hub was updated to ..."; a Start with Windows entry kept; and the notice offering only the hub with its own Update button (the stand-in always has app updates too, and does not answer that button). Those wait for the reinstall trial (`src-tauri/target/try-update`, not run again: your choice) or a signed 1.0.2. The preview's first load after starting showed no apps until it was reloaded.

For you, when you choose (owner steps from the review): rewrap each hub key with a 20+ character password, and make each hub's offline backup key (`docs/releasing.md`).

## First release (list item 1)

Done for both hubs by 2026-11-15: the hub keys made, both repositories public, both catalogs published, 1.0.0 and 1.0.1 released and signed. The footer links between the two hubs now open (both repositories are public). Still to do:

- [ ] Each app's quiet install switch: below, under "Installing, updating, removing".
- [x] 2026-11-17: the OpenStage catalog is republished (generated 2026-11-17 02:28 UTC). The build agent downloaded it from GitHub: its signature checks against the key in `brands/openstage/brand.json`, and it offers OpenStage Author 0.1.0 alpha 5, Recorder 0.1.0 alpha 5, OpenAssess 0.1.0 alpha 29, OpenExplainer 0.2.0 alpha 5, Capture Express 0.1.0 alpha 5, Guide 0.1.0 alpha 10 and PDF Remediator 0.3.0 alpha 10, with the hub entry still 1.0.1. Every app's icon is inside the catalog, and the eight icon files for 1.0.1 hubs on the release match their SHA-256 in it. Prism's catalog was already current.
- [x] 2026-11-18: republished (generated 2026-11-18 00:26 UTC) with OpenStage Studio and OpenStage Package Doctor under Desktop, no release, and Coming soon empty. The build agent downloaded it from GitHub: its signature checks against the key in `brands/openstage/brand.json`, every app's version is as before, the eight icon files for 1.0.1 hubs match their SHA-256, and apart from its date it is the catalog the 1.0.0, 1.0.1 and current hub code were shown and accepted.
- [x] 2026-11-18: republished again (generated 01:56 UTC) after Studio's and Package Doctor's repositories were made public. It offers OpenStage Studio 0.1.0 alpha 1 (its setup downloads without signing in, matches the catalog's SHA-256 and is signed by Jason Wrench) and carries Package Doctor's own icon; Package Doctor has no release yet. Signature, versions and the nine icon files for 1.0.1 hubs checked from GitHub.
- [x] 2026-11-18: the Prism catalog is republished (generated 04:00 UTC) with Prism Transcribe and Prism Survey. The build agent downloaded it from GitHub's public address: it and its signature match the files the script signed, the signature checks against the key in `brands/prism/brand.json`, and it offers PrismQDA 0.1.0 beta 3, PrismStatistics 0.2.2, Prism Reference Manager 0.1.3, Prism Transcribe 0.1.0 alpha 1 and Prism Survey 0.1.0 beta 1, with the hub entry still 1.0.1. All five icons are inside it; the two new ones match their files in `brands/prism/icons`. Both new setup addresses answer without signing in.
- [x] 2026-11-18: republished again (generated 04:09 UTC) expecting 0.1.0-alpha.1 for Prism Transcribe and 0.1.0-beta.3 for PrismQDA in Windows. The build agent checked it from GitHub's public address (signature, the same five versions and icons), and a development Prism Hub with `--print-view` reads it as fresh and shows Prism Transcribe installed at 0.1.0-alpha.1 with no update offered.
- [ ] Install Prism Transcribe and Prism Survey from Prism Hub: each progress bar shows, no pages; Windows lists each at 0.1.0; Open opens each. Every row shows its own icon.
- [x] 2026-11-18: republished (generated 04:11 UTC) with OpenStage Package Doctor 0.6.0, its first release (stable). Its setup downloads without signing in, matches the catalog's SHA-256 and the release's own .sha256.txt, and is signed by Jason Wrench. Signature and the nine icon files for 1.0.1 hubs checked from GitHub; every other app unchanged.
- [x] 2026-12-02: both catalogs checked against Suite 1.0 with `--dry-run` (nothing signed or uploaded). Every app's newest published release is found, its setup downloaded, its SHA-256 computed and its signature checked by the hubs' rule, with no problems: OpenStage Author 1.0.1, Recorder 1.0.0, OpenAssess 1.0.1, OpenExplainer (OpenStage Capture) 1.0.0, Capture Express 1.0.0, Guide 1.0.1, PDF Remediator 1.0.0, Studio 1.0.1 and Package Doctor 1.0.0; PrismQDA 1.0.0, PrismStatistics 1.0.0, Prism Reference Manager 1.0.0, Prism Transcribe 1.0.0 and Prism Survey 1.0.0. No preview is offered any more (each stable release is newer). No change to either apps.json was needed: each app's Windows name and program file at its 1.0 tag match. The 1.0 setup names are added to `setup-names.json`, so `npm test` checks every pattern against them.
- [ ] 2026-12-02: OpenStage Hub shows OpenExplainer as "OpenStage Capture" (your choice; `name` in `brands/openstage/apps.json`). Windows still lists it as OpenExplainer, so the hub finds it as before. After the catalog is published, check in an installed hub that its row reads OpenStage Capture, that one already installed still shows as installed, and that its Install, Update and Open buttons say "OpenStage Capture" to a screen reader.
- [ ] For you: publish both catalogs (Update OpenStage Catalog.bat, Update Prism Catalog.bat; each asks for its hub key's password). Run them after 1.0.2 is published, so the same run also offers hub 1.0.2. Every app moves to a new Windows version number (0.x to 1.0.x), so 1.0.1 hubs updating to these releases do not meet the same-version uninstaller problem.
- [ ] Install OpenStage Studio from the hub: its progress bar shows, no pages; Windows lists 0.1.0; Open opens it.
- [ ] Install OpenStage Package Doctor from the hub: its progress bar shows, no pages; Windows lists 0.6.0 as "OpenStage Package Doctor"; Open opens it (program file `openstage-package-doctor.exe`).
- [ ] In an installed hub, Check for updates offers those versions for the apps you have, and every row still shows its icon.

## Web links and planned apps (list item 2)

- [ ] OpenStage Scroll and Tutorial videos stay hidden until they have addresses. Scroll's will be its address on your server once it is deployed (Scroll's list item 1). Tell the build agent each address, or put it in `url` under `web` in `brands/openstage/apps.json`.
- [ ] OpenStage Studio and OpenStage Package Doctor are listed under Desktop now, reading "No release yet" with no Install button (your choice, 2026-11-17: `listedBeforeRelease` in `brands/openstage/apps.json`). When each repository is public with a signed release, the next Update OpenStage Catalog run lists it and Install appears by itself. OpenStage Rehearse stays out of the catalog until `jasonswrench-beep/openstage-rehearse` exists, then shows under Coming soon. If a repository gets a different name, change `repository` there.
- [ ] When each of them makes its first release, check its program file name and quiet switch in `brands/openstage/apps.json` (they are what a Tauri app made like the others would have).
- [ ] Check that openstageauthor.com shows what you want.

## One codebase (list item 3): before releasing 1.0.2

- [ ] Look over the change and commit it (nothing is committed yet).
- [ ] Build both hubs signed (`docs/releasing.md`), release 1.0.2 in each hub's own repository, then run both Update Catalog scripts.
- [ ] OpenStage's catalog carries each icon twice for now: inside the catalog for 1.0.2, and as a separate file for 1.0.1 (`alsoPublishIconFiles` in `brands/openstage/apps.json`), so installed 1.0.1 hubs keep their icons. Some weeks after 1.0.2 is out, remove that setting.
- [ ] An installed Prism Hub 1.0.1 keeps its icons throughout (it already reads them from inside the catalog) and also offers 1.0.2.

## The window (installed hub, not the development copy), for each hub

- [ ] It opens about 470 by 720 with the hub's own icon and name (the OpenStage Suite icon and "OpenStage Hub"; the PrismOpenResearch icon and "Prism Hub").
- [ ] OpenStage Hub lists its seven apps, then OpenStage Studio and OpenStage Package Doctor reading "No release yet", and the Web links. Prism Hub lists its five apps (Prism Transcribe and Prism Survey last). Every app shows its own icon.
- [ ] First run asks about Start with Windows once, with "Not now" first. It does not ask again.
- [ ] Apps installed before the hub show as installed. Open opens each one.
- [ ] The status line reads "Checked for updates just now"; after 10 minutes and bringing the window back, "10 minutes ago".
- [ ] Ctrl and plus zooms to 200 percent; everything still fits and works.
- [ ] Windows' display scale at 200 percent: the window is sharp and fits.
- [ ] NVDA: every button names its app ("Install OpenStage Guide", "Install Prism Reference Manager"); progress stages and failures are read; the menus and dialogs are read as menus and dialogs.
- [ ] NVDA with Update all: the button reads "Update all 3 apps, then the hub"; each app's stages are read as it goes; the closing sentence is read.
- [ ] Windows' contrast themes and dark mode: the text and buttons can still be seen (Prism Hub's navy buttons too).

## Installing, updating, removing (on a clean Windows account)

Each app's quiet switch has not yet been tried. For each app, try Install, then Uninstall, then Install again:

- [ ] OpenStage Author (`/P`): its progress bar shows, no pages; installed; Windows lists 0.1.0.
- [ ] OpenStage Recorder (`/P`)
- [ ] OpenAssess (`/P`)
- [ ] OpenExplainer (`/P`)
- [ ] OpenStage Guide (`/P`)
- [ ] PDF Remediator (`/S`): installs with no window at all (its installer has no progress-bar-only mode). Say if you would rather it showed its pages.
- [ ] OpenStage Capture Express (`/SILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER`): its progress window shows, no questions.
- [ ] PrismQDA (`/P`): its progress bar shows, no pages; Windows lists 0.1.0-beta.3 (its installer is built with the whole version, like Transcribe's; the catalog now expects that). If Windows lists 0.1.0 instead, the hub says so after the install: tell the build agent, and `windowsListsFullVersion` comes off PrismQDA in `brands/prism/apps.json`.
- [ ] PrismStatistics (`/P`)
- [ ] Prism Reference Manager (`/P`)
- [ ] Prism Transcribe (`/P`): its progress bar shows, no pages, and Open starts `prism-transcribe.exe`. 2026-11-18, first try: it installed (into `AppData\Local\Prism Transcribe`, with `prism-transcribe.exe`), but the hub said "Windows lists Prism Transcribe as version 0.1.0-alpha.1, not 0.1.0": its installer is built with the whole version. The catalog now expects 0.1.0-alpha.1 (`windowsListsFullVersion`). After the catalog is republished, Check for updates: its row shows installed 0.1.0-alpha.1 with no update offered, and Reinstall from its menu ends without that message.
- [ ] Prism Survey (`/P`): its progress bar shows, no pages; Windows lists "Prism Survey" 0.1.0, and Open starts `prismsurvey-app.exe` (read from its build files, as for Transcribe). Its release was published as `v0.1.0-preview.2`, a version the hub does not read; on 2026-11-18 the build agent added the tag `v0.1.0-beta.1` at the same commit (6954716) and moved the release to it, marked pre-release, with the same signed setup. Later Survey releases need alpha, beta or rc in the tag.
- [ ] Uninstall of each app still works (its uninstaller is now checked for your signature first): try one Tauri app, PDF Remediator and Capture Express. On 2026-11-25 the uninstallers of all ten apps and both hubs installed on your PC passed that check (they were read, not run).
- [ ] Uninstall says the app's documents and projects stay; afterwards they are still there and the app is gone from Windows' list.
- [ ] With hub 1.0.2, update OpenStage Guide from alpha 10 to alpha 11 (Windows very likely shows 0.1.0 for both), and Reinstall an app: its settings, taskbar pin, desktop and Start menu shortcuts and any start-up entry are as they were, and a desktop shortcut you deleted does not come back.
- [ ] Update with the app open: the row says "Close ... to continue"; closing it lets the update go on. The hub never closes it.
- [ ] Update all with two or more updates and one app open: the closed apps update one after another, then the open one waits with "Close ... to continue". The notice reads "Updating 1 of 3: ..." throughout, and the status line ends with "All 3 apps updated."
- [ ] Update all with a newer hub in the catalog (after 1.0.3 exists): the apps first, then the hub closes, updates and restarts.
- [ ] Install all on a clean account: it asks first (naming the apps and the download size), then installs them one after another. Stop part way: the app being downloaded is cancelled and the rest are left.
- [ ] During Update all, press Install on another app: it downloads, says it waits for another installer to finish, and installs after. Uninstall and Reinstall of an app waiting its turn are greyed out until Stop. While a row's own install is running, the hub does not update itself.
- [ ] Close the window to the tray during Update all: it carries on; reopening the window shows how far it has got.
- [ ] Cancel while downloading: nothing is installed and the download folder (`%LOCALAPPDATA%\org.openstage.hub\downloads`, or `org.prismopenresearch.hub` for Prism Hub) is empty.
- [ ] Unplug the network part way through a download: a plain sentence and Retry.
- [ ] No step asks for administrator rights.

## Tray and start-up

- [ ] Turn on Start with Windows; sign out and in: the hub is in the tray with no window, within about a second.
- [ ] Left click opens the window; right click lists the installed apps (each opens), Check for updates, Settings, Quit.
- [ ] Closing the window leaves the hub in the tray; Task Manager shows it under 30 MB with the window closed.
- [ ] Turn off Keep running in the tray: closing the window quits the hub.
- [ ] After a catalog update with a newer app release: the tray icon shows its dot, and one Windows notification arrives, not repeated the next day.
- [ ] With both hubs installed and both set to Start with Windows: each starts in the tray with its own icon, and they do not get in each other's way.

## Offline

- [ ] With the network unplugged: every app still listed with its icon, installed versions shown, Open works, Install and Update show "Offline", the status says "Offline, showing what is installed".
- [ ] Plug it back in and reopen the window: the catalog is fetched again.

## The hub updating itself

- [ ] With 1.0.2 published and both catalogs updated: each installed hub shows "A new version of the hub is ready"; Update closes the hub, its installer's progress bar shows, the new hub starts and says it was updated. (The first update made by 1.0.2's own new code is 1.0.2 to 1.0.3: its installer now starts the new hub itself. With Start with Windows on, it stays on.)

## IT policy file

- [ ] Each setting in `docs/policy.md`, one at a time, with `policy.json` beside the installed `openstage-hub.exe` (and once beside `prism-hub.exe`).

## Uninstalling the hub

- [ ] Removes the hub, its start-up entry and its folder in `%LOCALAPPDATA%`. Every app is still installed and opens. Uninstalling one hub leaves the other hub working.

## The GPU Voice Pack add-on (once its signed installer is released)

Checked by the build agent on 2026-11-28, not released (comes with 1.0.2): `npm test` (21 tests) and `npm run typecheck` pass; built as each hub, `cargo test` passes 42 tests. This PC's adapters read as vendor numbers 10DE and 8086, so the pack would be listed here. In the browser preview: the Add-ons section with its line, a pretend install, the row with no Open, the focus moving to the row's More button when Install goes, the uninstall question and Escape; `?no-add-on` hides the section.

- [ ] On a PC with the graphics cards the pack is built for: both hubs list the pack under Add-ons, with its line. On one without (or with the adapter disabled): neither does.
- [ ] Signed in as a second standard account, a `%ProgramData%\GPU Voice Pack` folder made by that account (before the pack is installed) leaves the first account's hubs offering Install, and the pack's installer refuses the folder.
- [ ] Install from each hub: the pack's progress bar, no administrator prompt, then "1.0.0 installed". `%ProgramData%\GPU Voice Pack` can be changed only by the installing account (another standard account cannot add a file to it).
- [ ] With PrismQDA (or Author) open, Install, Update and Uninstall each wait and say "Close PrismQDA to continue"; closing it lets them go on.
- [ ] A newer release in the catalog: the update notice counts it, and Update all updates it with the apps. Install all never includes it.
- [ ] Uninstall removes it; the row offers Install again.
- [ ] With the pack installed, give BUILTIN\Users write permission on its folder (`icacls "%ProgramData%\GPU Voice Pack" /grant *S-1-5-32-545:(OI)(CI)(W)`): the row offers Install again, and Uninstall (from before the change) says the folder can be changed by other accounts and runs nothing.

## A Mac version (list item 4)

Built by the build agent on 2026-12-06, not released yet. Checked on this PC: the Mac code type-checks for Apple silicon as each hub; `npm test` (23 tests) and `npm run typecheck` pass; built as each hub for Windows, `cargo test` passes 48 tests; the catalog script's dry run finds each Mac image (OpenAssess, OpenStage Guide, OpenStage Package Doctor; PrismQDA, PrismStatistics, Prism Reference Manager, Prism Transcribe, Prism Survey) and matches it with its published `.sha256`. The Mac tests themselves run on GitHub's Mac runner (Actions, Mac tests). Everything below needs an Apple silicon Mac.

- [ ] Open `OpenStage-Hub-<version>-mac-apple-silicon.dmg`, drag the hub to Applications and open it: no warning that it is from an unidentified developer.
- [ ] The Desktop list shows OpenAssess, OpenStage Guide and OpenStage Package Doctor with Install; Recorder, Capture, Capture Express, PDF Remediator, Studio and Author show under Not on Mac yet (on Windows that heading reads Coming soon). VoiceOver reads the heading as Not on Mac yet. Prism Hub: its five apps all show with Install.
- [ ] Install an app: progress, then "<version> installed". The app is in `/Applications`, opens without a warning, and Open in the hub opens it.
- [ ] With the app open, Reinstall waits and says to close it; quitting the app lets it go on.
- [ ] Show in Finder shows the app selected. Move to Trash asks first, puts it in the Trash, and the row offers Install again; putting it back from the Trash shows it installed.
- [ ] As a standard (not administrator) account that cannot write to `/Applications`: Install puts the app in `~/Applications`, with no password asked.
- [ ] Open at login: on, log out and in, the hub is in the menu bar with no window; off, it does not start. Keep running in the menu bar: closing the window leaves it there; Quit from its menu ends it.
- [ ] With `/Library/Application Support/OpenStage Hub/policy.json` made by an administrator, each setting in `docs/policy.md` does what it says.
- [ ] Hub update: with a newer `hubMac` in the catalog, Update closes the hub, the new one opens by itself and says "The hub was updated to ...", and only one copy of the hub is in Applications.
- [ ] Keyboard and VoiceOver: every control in reading order, Escape closes the menus and dialogs, and each button names its app.

### Prism Hub first, and what the code could not settle

Prism Hub goes first, because all five of its apps already have Mac releases. A signed, notarized test image (`Prism-Hub-test-<commit>-mac-apple-silicon.dmg`) comes from Actions, Mac hubs, Run workflow with the tag box empty and Prism chosen. The items above apply to it with Prism's names; these are the ones only a real Mac can answer.

- [ ] Open the test image, drag Prism Hub to Applications, open it: no warning. The window shows PrismQDA, PrismStatistics, Prism Reference Manager, Prism Transcribe and Prism Survey, each with Install. (Prism's catalog with Mac entries was published on 2026-12-06.)
- [ ] Licence screens: each suite app's disk image shows its licence and asks to agree before it opens. Install each of the five Prism apps (and Package Doctor in OpenStage Hub): none stops at the licence, none leaves a licence window or a mounted disk in the Finder's sidebar afterwards, and `hdiutil info` in Terminal lists no image left open.
- [ ] App Management: macOS 13 and later may ask "Prism Hub would like to update or delete other applications" (System Settings, Privacy & Security, App Management) the first time the hub replaces an app that is already in Applications. Update an installed Prism app from the hub: note whether the Mac asks, what it says, and whether the update goes on after Allow. Then turn the hub off in App Management and update again: the hub must say plainly that it was not allowed, and the old app must still be there and open.
- [ ] The same App Management check when the app was installed by dragging it from its own image (not by the hub), and when it is in `~/Applications`.
- [ ] Hub update in place: put the test image's Prism Hub in Applications, then with a catalog whose `hubMac` names a newer image, Update. The new hub opens by itself, and the old copy is gone (not left beside it as a hidden `.Prism Hub.app.hub-old-...`).
- [ ] Prism Hub in `~/Applications` (a standard account): installs, updates and its own update all work there, with no password asked.
