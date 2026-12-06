# The catalog

## Updating it

Each hub has its own catalog, made from its own list of apps. After any app release, double-click **Update OpenStage Catalog.bat** (OpenStage Hub) or **Update Prism Catalog.bat** (Prism Hub). It:

1. reads each repository's newest published stable and preview releases (drafts never count);
2. finds each setup file by the app's `setupPattern`, downloads any it has not checked before, computes its SHA-256 and checks its code signature (valid, timestamped, signed by the expected signer). It stops if any app's repository is not the `allowedOwner`'s, or its signer is not the brand's, because hubs would refuse the catalog;
3. lists every setup file that is missing or not properly signed and stops if there is any, before signing anything;
4. puts each app's icon into the catalog as a picture, prints a table of what changed, asks for that hub key's password, signs the catalog, checks the signature against the key built into the hub, and uploads both files to the release named `catalog` in that hub's repository.

Until it runs, the hub keeps offering the previous version, which is safe.

Options (from a console): `--dry-run` checks everything and shows the table but signs and uploads nothing; `--local` signs but leaves the files in `brands/<brand>/out` instead of uploading.

It needs Node.js and the GitHub command line (`gh`), signed in as the owner. Checked setup files are remembered in `brands/<brand>/work/checked.json` by GitHub's own SHA-256 of each file, so each is downloaded once.

## The source file: `brands/<brand>/apps.json`

`brands/openstage/apps.json` for OpenStage Hub, `brands/prism/apps.json` for Prism Hub. The facts GitHub cannot tell the script:

| Field | Meaning |
| --- | --- |
| `id` | Short name, lower case, used by the hub and the policy file |
| `name` | As shown in the hub |
| `mark` | `letters` (one or two) and `color` (`#RRGGBB`) for the round mark, and `icon`: the app's own icon, an SVG or PNG of at most 32 KB in the brand's folder (`icons/<id>.png` or `.svg`, taken from the app's own icon files). The script puts the picture inside the signed catalog as a `data:` address, so the hub never downloads it and has it offline. An SVG with a script in it is refused. Without an icon the round mark is shown |
| `description` | One line |
| `repository` | `owner/name` on GitHub |
| `installedAs` | The name Windows lists in installed apps (DisplayName) |
| `programFile` | The program's file name inside its install folder |
| `quietSwitch` | The installer's switches for an install with no questions that shows its progress bar. To one that has `/P`, the hub adds `/UPDATE` when the app is already installed (how-it-works.md) |
| `quietUninstallSwitch` | The switches the uninstaller is run with (default `/S`). Switches in Windows' own list are never used |
| `expectedSigner` | The name on the code signature. It must be the one in the brand's `brand.json`: the script stops, and hubs refuse the catalog, if it is any other |
| `setupPattern` | A regular expression matching exactly one file of a release: its setup |
| `ignoreTags` | Releases never to list (for example, ones published before code signing began) |
| `extras` | Other downloads: `name`, `description` and a `pattern` matching the file |
| `windowsVersion` | Only if Windows lists something other than the release's three numbers |
| `windowsListsFullVersion` | For an app whose installer is built with the pre-release part in its version (PrismQDA, Prism Transcribe): Windows lists the whole version (`0.1.0-alpha.1`), so the catalog expects that for every release |
| `minimumHubVersion` | Only if this entry needs a newer hub |
| `listedBeforeRelease` | For an app about to come out (OpenStage Studio and OpenStage Package Doctor, Jason's choice on 2026-11-17): a Desktop row now, reading "No release yet" with no Install button and no What's new, until its repository is public and has a published release; from then on its release is listed and Install appears, with no change to this file |
| `comingSoonUntilReleased` | For an app still being made: listed under Coming soon, with its mark, until its repository is public and has a published release; from then on it is a Desktop row like the others, with no change to this file |
| `mac` | Only for an app with a Mac version: `bundleId` (the app's bundle identifier, which the installed app and its signature must have), `appName` (its folder name in Applications, such as `OpenAssess.app`) and `setupPattern` (a regular expression matching exactly one file of a release: its Apple silicon disk image, `<Name>-<version>-mac-apple-silicon.dmg`). The script takes the image's SHA-256 from GitHub and checks it against the `.sha256` file published beside the image; when either is missing it downloads the image and computes it. A release without a matching image has no Mac version, and an app with no Mac release at all shows under Coming soon on a Mac |
| `hiddenUntilRepositoryExists` | For a planned app whose repository has not been made yet (OpenStage Rehearse): left out of the catalog altogether until the repository exists (private is enough). Used with `comingSoonUntilReleased`, so it then shows under Coming soon until it is released |

At the top of the file, `alsoPublishIconFiles` (OpenStage only, for now) also publishes each PNG icon as a separate file beside the catalog, named in the app's `icon` entry, the way OpenStage Hub 1.0.1 reads icons; newer hubs ignore it.

The `hub` entry names the hub's own repository and its Windows `setupPattern`, and `macPattern` for the hub's Mac image.

`web` lists the Web section (an entry with an empty `url` is left out until it has one), and `comingSoon` the Coming soon section.

### Add-ons

`addOns` lists add-ons ([how-it-works.md](how-it-works.md), "Add-ons"). Each entry has the fields of an app except `programFile` and `extras`, and an `addOn` object:

| Field | Meaning |
| --- | --- |
| `addOn.requiresGpuVendor` | The PCI vendor number (four hex digits) of the graphics cards it is built for. The hub lists it only on a computer with an adapter that has that number |
| `addOn.programDataFolder` | Its folder under `%ProgramData%`, one plain name. Its `version.json` says which release is installed |
| `addOn.usedBy` | The apps that use it, each `name`, `installedAs` and `programFile` as in its own entry (from either hub). None may be open while it is installed, updated or removed |

An add-on goes into the catalog only once its signed installer is released: until its repository is public and has a published release, the script leaves it out with a note and carries on. The script checks the `addOn` facts before downloading anything, by the hubs' own rules.

The GPU Voice Pack is not in either `apps.json` yet. Once its signed installer is released, its entry goes in both, with `quietSwitch`, `quietUninstallSwitch`, `installedAs` and `setupPattern` taken from the real installer:

```json
"addOns": [
  {
    "id": "gpu-voice-pack",
    "name": "GPU Voice Pack",
    "mark": { "letters": "gv", "color": "#RRGGBB" },
    "description": "Faster voices and transcription for PrismQDA, Prism Transcribe, OpenStage Studio and OpenStage Author.",
    "repository": "jasonswrench-beep/gpu-voice-pack",
    "installedAs": "GPU Voice Pack",
    "quietSwitch": ["/P"],
    "expectedSigner": "Jason Wrench",
    "setupPattern": "^GPU-Voice-Pack-.*-Setup\\.exe$",
    "addOn": {
      "requiresGpuVendor": "10DE",
      "programDataFolder": "GPU Voice Pack",
      "usedBy": [
        { "name": "PrismQDA", "installedAs": "PrismQDA", "programFile": "prismqda-app.exe" },
        { "name": "Prism Transcribe", "installedAs": "Prism Transcribe", "programFile": "..." },
        { "name": "OpenStage Studio", "installedAs": "OpenStage Studio", "programFile": "..." },
        { "name": "OpenStage Author", "installedAs": "OpenStage Author", "programFile": "..." }
      ]
    }
  }
]
```

Its releases come from a repository of its own, with plain version tags (`v1.0.0`), so they are never mixed up with PrismQDA's (Jason's choice, 2026-11-28).

### The installers' quiet switches today

| Apps | Installer | Switch | Tried |
| --- | --- | --- | --- |
| Author, Recorder, Assess, Explainer, Guide; PrismQDA, PrismStatistics, Prism Reference Manager, Prism Transcribe, Prism Survey | The suite's standard per-user installer (Tauri's NSIS) | `/P`: no questions, its progress bar shown | Not yet (TESTING-TODO.md) |
| PDF Remediator | Its own NSIS script, following Tauri's switches | `/S`: silent, no progress bar (it has no `/P`) | Not yet |
| Capture Express | Inno Setup | `/SILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER` | Not yet |

## The published file

Named in the brand file (`catalog.file`): `openstage-catalog.json` for OpenStage Hub and `prism-catalog.json` for Prism Hub, each signed as `<file>.sig` (the Ed25519 signature of the file's exact bytes, in base64, with that hub's key):

```json
{
  "format": 1,
  "generated": "2026-11-15T18:04:00Z",
  "minimumHubVersion": "1.0.0",
  "hub": { "version": "1.0.0", "windowsVersion": "1.0.0", "url": "...", "sha256": "...", "size": 0, "releasePage": "..." },
  "apps": [
    {
      "id": "openexplainer", "name": "OpenExplainer", "mark": { "letters": "ex", "color": "#6B5BD2", "icon": "data:image/png;base64,..." },
      "description": "...", "repository": "jasonswrench-beep/OpenExplainer",
      "installedAs": "OpenExplainer", "programFile": "openexplainer.exe", "quietSwitch": ["/P"], "expectedSigner": "Jason Wrench",
      "stable": null,
      "preview": {
        "version": "0.2.0-alpha.4", "windowsVersion": "0.2.0",
        "url": "https://github.com/jasonswrench-beep/OpenExplainer/releases/download/v0.2.0-alpha.4/OpenExplainer-0.2.0-alpha.4-Setup.exe",
        "sha256": "...", "size": 15247912,
        "releasePage": "https://github.com/jasonswrench-beep/OpenExplainer/releases/tag/v0.2.0-alpha.4"
      },
      "extras": []
    }
  ],
  "web": [{ "id": "roadmap", "name": "Roadmap and feature requests", "description": "...", "url": "https://..." }],
  "comingSoon": [{ "id": "openstage-studio", "name": "OpenStage Studio", "description": "..." }],
  "addOns": []
}
```

An app with a Mac version also has a `mac` entry: `bundleId`, `appName`, and `stable` and `preview` releases, each with `version`, `url` (a `.dmg` in the app's own releases), `sha256`, `size` and `releasePage`. The hub's own Mac image is in `hubMac`, with the same fields. Windows hubs ignore both. A Mac hub uses only these: an app's Windows releases and extras are never offered there, an app without a Mac release is shown under Coming soon, add-ons are not listed, and `hubMac` is its own update.

A new field can be added without breaking older hubs (they ignore what they do not know). OpenStage Hub 1.0.1 reads icons from the separate `apps[].icon` file entry, not `mark.icon`, which is why OpenStage's catalog carries both for now. A change older hubs would misread raises `format` or `minimumHubVersion`, and those hubs then show only their update banner.

## Stable and preview

With **Offer preview versions** on (the default while the suite is in preview), the hub offers the newer of an app's stable and preview releases. With it off, it offers the stable release, or the preview marked Preview when there is no stable one. Turning previews off never pushes anyone backward: they keep their version until a stable one passes it. A policy file can turn previews off entirely (see [policy.md](policy.md)).

A release is a preview when its version has a pre-release part (`0.1.0-beta.2`), and stable when it has none (`0.2.1`). GitHub's pre-release mark is not read, so an app that wants a release shown as a preview gives it a version with a pre-release part.
