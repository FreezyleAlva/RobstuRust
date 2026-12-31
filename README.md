<p align="center">
  <img src="assets/banner.svg" width="100%"
    alt="RobstuRust 0.1.1, an external add-on for Roblox Studio on Windows x64, written in Rust by Freezyle of AlvaStudio, Indonesia">
</p>

<p align="center">
  <a href="https://github.com/FreezyleAlva/RobstuRust/actions/workflows/windows.yml"><img src="https://github.com/FreezyleAlva/RobstuRust/actions/workflows/windows.yml/badge.svg" alt="Windows x64 test status"></a>
</p>

<p align="center">
  <a href="#quick-start"><b>Quick start</b></a> ·
  <a href="#commands"><b>Commands</b></a> ·
  <a href="#guides"><b>Guides</b></a> ·
  <a href="#releases-and-build-provenance"><b>Releases</b></a> ·
  <a href="#developer"><b>Developer</b></a>
</p>

# RobstuRust 0.1.1

**A Roblox Studio companion written in Rust.** RobstuRust gives physical RAM back to Windows when you minimize an editor, monitors Studio's RAM and CPU, and packs glTF exports into GLB. It runs as a separate Windows process, so there is no plugin to install in Studio.

> [!NOTE]
> **Preview status.** Boost has been measured on one PC, so your numbers will differ. It lowers the physical RAM of a minimized editor. It does not lower Studio's CPU use or the memory Studio has reserved. While every window is visible, Boost changes nothing.

## Features

| Feature | Command | What it does |
| --- | --- | --- |
| **Boost** | `start` | Releases the physical RAM of minimized editors and runs them in Windows efficiency mode until you reopen the window. |
| **Monitor** | `trace` | Records RAM and CPU during a playtest into an HTML or JSON report. |
| **A/B test** | `bench` | Compares Normal and Boost on the same windows. |
| **Script Analysis** | `analysis` | Prepares a VS Code workspace with Luau LSP, outside Studio. |
| **GLB export** | `glb` | Packs a glTF file and its textures into a single file. |
| **PC check** | `doctor` | Checks the Studio installation, signature, RAM and CPU. |

RobstuRust does not replace the Studio engine, modify its program files, lower graphics quality or disable plugins.

## How Boost works

<p align="center">
  <img src="assets/boost-flow.svg" width="100%" alt="Minimize an editor, wait 8 seconds, RobstuRust releases its physical RAM and turns on efficiency mode, then data loads back when the window is reopened">
</p>

## Measured results

Tested on December 31, 2026 with Windows 11, 10 GB of RAM and Studio 0.751. Each run used a real Studio window that was opened, minimized for 20 seconds or more, then reopened.

| Test map | Studio RAM before | While minimized | Free RAM on the PC |
| --- | ---: | ---: | ---: |
| 4,837 parts | 2,135 MiB | 443 MiB | 625 to 1,960 MiB |
| 10,066 parts, 675 scripts | 2,454 MiB | 335 MiB | 270 to 1,568 MiB |

- On the larger map, object count, positions, sizes and script checksums were identical before and after.
- RAM returns gradually as Studio touches its data again. On the larger map it settled near 1.1 GB while in use.
- With about 1 GB of free RAM, reopening caused no visible stutter. With under 200 MB free, the first seconds had pauses of 1 to 2 seconds.
- Windows compresses or pages out released memory, so free RAM rises by less than Studio's RAM drops. Page file use can increase.

Run `trace` or `doctor` to see the numbers on your own PC.

## Quick start

You need Windows x64, Roblox Studio and Node.js x64 version 20 or newer.

### Run with npx

Rust is not required. Open PowerShell and run the published release directly.

```powershell
npx.cmd --yes https://github.com/FreezyleAlva/RobstuRust/releases/download/v0.1.1/robsturust-0.1.1.tgz doctor
npx.cmd --yes https://github.com/FreezyleAlva/RobstuRust/releases/download/v0.1.1/robsturust-0.1.1.tgz start
```

`doctor` checks your PC and Studio without changing anything. `start` runs Boost. Minimize the editor you are not using, and press Ctrl+C in the Rust console to stop. You can also download the file from the [Releases page](https://github.com/FreezyleAlva/RobstuRust/releases) and [verify where it came from](#releases-and-build-provenance) first.

### From source

Also install stable Rust for x64 and the Windows linker. Open PowerShell in the folder that contains `package.json`.

```powershell
npm.cmd run build
npx.cmd . --verify
npx.cmd . doctor
npx.cmd . start
```

Minimize the editor you are not using. Press Ctrl+C in the Rust console to stop.

| File | Contents |
| --- | --- |
| `robsturust-0.1.1.tgz` | npm package with the compiled Windows program. |
| `RobstuRust-0.1.1.zip` | Rust source, Node.js code, tests and GitHub workflows. Contains no `.exe`. |

The examples below use `npx.cmd .` from the source folder. With the published release, replace the dot with the npx link above, or with `.\robsturust-0.1.1.tgz` if you downloaded it.

> [!TIP]
> Program messages and `--help` are currently in Indonesian.

## Commands

| Command | Purpose |
| --- | --- |
| `start` | Runs Boost in its own console for 30 minutes. |
| `boost` | Runs Boost in the current terminal. |
| `bench` | Tests Normal and Boost one after the other. |
| `trace` | Records every Studio process, including those created during Play. |
| `watch` | Measures one Studio process for 20 seconds. |
| `compare A B` | Compares two JSON recordings from the same PC. |
| `analysis FOLDER` | Creates a Luau LSP workspace. |
| `normal` | Opens Studio with no extra options. |
| `glb FILE.gltf` | Packs glTF into GLB. |
| `doctor` | Checks that the PC and Studio are ready. |

Run `npx.cmd . --help` to see every option.

## Guides

<details>
<summary><b>Large maps and multiple windows</b></summary>

1. Open your editors as usual. Minimize only the ones you are not using. Keep servers, test clients, captures, exports and important animations visible.
2. Run `npx.cmd . start` before you begin a playtest. A separate Rust console runs Boost for 30 minutes, and the Node and npm processes that launched it can exit. Watch the Rust console for messages. To keep all output in the original terminal, use `npx.cmd . boost`.
3. Start the playtest. Studio processes created after the initial snapshot never become targets. Keep any client you want to watch visible. Use `--pid` with an editor PID from `doctor` to limit Boost to one process.
4. Reopen an editor to restore its policy on the next poll. Press Ctrl+C in the Rust console to end the session early. Do not force-close the process.

| Condition | Action |
| --- | --- |
| A window is visible, focus is unknown or there is no window | Applies no policy. Restores any change it still manages. |
| Every window of a candidate stays minimized for 8 seconds | Requests EcoQoS on Windows 11, or LowQoS on Windows 10 where available. Windows decides the scheduling. |
| Available RAM drops below 15% | For the same candidates only, requests Below Normal memory priority. Returns to Normal once at least 22% is available or a window is visible. |
| Windows denies access, the API is missing or a policy is already set | Shows a message. Changes made by other applications are respected. |
| An editor using at least 512 MB is minimized for 8 seconds | Releases its physical RAM once. It can happen again after you reopen and minimize the window. Use `--keep-ram` to turn this off. |
| Optional `--idle-timers` | Asks Windows to ignore high-resolution timer requests in the background. This can change callback timing. Off by default. |

The 8 second, 15% and 22% thresholds are RobstuRust's initial choices. QoS favors energy efficiency and can slow background work. CPU percentage may stay the same or rise. Memory priority hints to Windows how to treat memory pages in the working set. The RAM release uses the documented Windows EmptyWorkingSet call. Studio keeps all of its data and its private commit stays the same, but released pages move to compressed memory or the page file and are loaded again when used. Switching windows can feel slow for a moment, mostly on a PC that is already out of RAM.

Boost checks the signed installation path, PIDs in the current Windows session, parent processes in the initial snapshot and window state. Processes whose parent is also Studio in that snapshot are excluded. This cannot identify editor, server or client roles with certainty. Do not minimize a process that must run in real time. Tabs in one process share a policy. Processes created after the snapshot can be recorded by trace without becoming Boost targets.

RobstuRust does not change CPU priority classes, cap FPS, suspend processes, clear the memory of other programs or make permanent system changes. It checks about every 800 ms while waiting and every 200 ms while a policy is active. Windows can delay a check. Restoration is attempted on Ctrl+C, on normal exit and when the console closes. If the tool is force-stopped, save your work and reopen the affected Studio processes to start fresh sessions.

#### Testing Boost

`bench` leaves the RAM release out, because its effect would carry over into the next phase. It compares QoS and memory priority only.

Wait until server and client processes are stable. Choose one separate editor that can be minimized and one other Studio window that stays visible. End any earlier Boost session. Run the first command, then focus Studio within eight seconds. Do not change focus until both phases finish. Then repeat in reverse order.

```powershell
npx.cmd . bench --seconds 45 --out results-ab.json
npx.cmd . bench --seconds 45 --reverse --out results-ba.json
```

Each phase has a 10 second preparation period. Results show Boost minus Normal. The test stops if a process, focus or window state changes, or if no policy is active. Increases in resource use are still shown. Check how many QoS and memory samples were actually active. If there were none, do not attribute metric changes to that policy. Check frame time with MicroProfiler. A lower CPU number can simply mean that work ran more slowly.

</details>

<details>
<summary><b>RAM grows while the editor is idle</b></summary>

`analysis` prepares an external editor profile without changing Studio. Point it at your project's script folder, not at a .rbxl file. It also works from a source checkout that has not been built.

```powershell
npx.cmd . analysis "D:\Projects\LargeMap"
```

1. Make sure the scripts exist on disk. For regular Studio projects, use [Script Sync](https://create.roblox.com/docs/scripting/sync) on selected scripts. Make a copy first. If you already use Rojo, keep that workflow and do not run two sync mechanisms on the same files.
2. Open the `RobstuRust.code-workspace` file created in that folder with VS Code. Install the recommended [Luau Language Server](https://marketplace.visualstudio.com/items?itemName=JohnnyMorganz.luau-lsp) extension. The workspace selects the Roblox platform and uses a sourcemap if one exists. If there is a default.project.json but no sourcemap, generate one with Rojo if you need it. The command does not download an editor, run a generator, overwrite a workspace or change .vscode.
3. Confirm diagnostics in the Problems panel with a local test script. TESTING.md has a negative test example. Without a sourcemap, DataModel references can be incomplete. External and Studio diagnostics may differ.
4. Note Studio's initial setting and take a baseline recording. If analysis is already off, do not turn it on just to trigger the problem. Compare on the same, safe project. Start each recording from the terminal, return focus to Studio before the delay ends, then keep it there.

```powershell
npx.cmd . trace --delay 8 --seconds 120 --out baseline.json
```

5. If the symptoms match and external diagnostics work, find **Enable Script Analysis** in Studio Settings. Turn it off yourself, save your work, then reopen Studio. Roblox restricts access to this property. The profile does not edit XML or run scripts to change it. If your build does not offer the option, leave the value as it is.
6. Repeat with the same map, camera, version, plugins and process count. Keep VS Code and the LSP in the same state to isolate the effect of the setting. To measure the cost of switching the whole workflow, also record a separate pair with VS Code open only in the second phase.

```powershell
npx.cmd . trace --delay 8 --seconds 120 --out external.json
npx.cmd . compare baseline.json external.json
```

7. Compare whole-PC CPU and available RAM together with the Studio numbers. Commit growth is the difference from start to end in MiB per minute. A positive value in one recording does not prove a leak. If diagnostics disappear or the overall load gets worse, restore the initial setting and reopen Studio. The external profile only changes the newly created workspace.

`compare` needs stable JSON traces of at least 15 seconds, matching durations, a constant process count, one Studio window in front and no missing samples. It checks logical CPU count and RAM capacity, but does not store machine identity, window titles or place names. Keeping the conditions equal is up to you.

</details>

<details>
<summary><b>Monitoring Play, Stop and new clients</b></summary>

```powershell
npx.cmd . trace --seconds 180 --out playtest.html
```

Run two or three Play and Stop cycles. Open the local HTML file, choose a metric and scrub through time. When the process count changes, use this report to read each session. `compare` is for stable phases only. A simulated example is available at [examples/preview.html](examples/preview.html).

| Metric | Meaning |
| --- | --- |
| Working set | Physical RAM used by a process, including shared pages. Adding processes together can count the same page more than once. |
| Private RAM | The private part of the working set, if Windows provides the EX2 counter. Unavailable values are left blank. |
| Private commit | Private allocations guaranteed by the system. Some can live outside physical RAM. |
| Studio CPU | Kernel and user time of the process over the interval, normalized to the logical CPU count. |
| Whole-PC CPU | System activity, including browsers, external editors and other programs. Left blank above 64 logical CPUs. |
| Page faults in bench | Count per second, covering soft and hard faults. It cannot be read directly as disk activity. |

</details>

<details>
<summary><b>Launching Studio and exporting GLB</b></summary>

```powershell
npx.cmd . normal
npx.cmd . normal --new
npx.cmd . normal --place "D:\Projects\LargeMap.rbxl" --dry-run
npx.cmd . glb --out "D:\Exports\Map.glb" "D:\Exports\Map.gltf"
```

Without `--place` or `--new`, the launcher avoids opening another process if Studio is detected. Automatic discovery looks for RobloxStudio.exe and RobloxStudioBeta.exe in Roblox/Versions/version-* under LocalAppData and Program Files. `--studio` accepts a full path. The launcher and Boost check for a Roblox Corporation signature. Read-only sensors match by file name and session, so another process with the same name can affect results.

GLB packs glTF 2.0 exports with .bin buffers and PNG or JPEG images, either local or as data URIs. `--out` works before or after the input. Images with identical local URIs share one payload without changing pixels, names or samplers. Only use exports you trust. It does not download resources, convert OBJ or read .rbxl files directly. Use Studio's import and export tools for the formats they support. The JSON limit is 128 MiB, and the total GLB size must stay below 4 GiB. Meshopt, WebP and BasisU are not supported yet. Reports and GLB output always go to new files.

</details>

<details>
<summary><b>Removing the old prototype toolbar</b></summary>

This section is only for people who used the prototype before the public release. If its old profile is still active, click **Pulihkan** (Restore) on that toolbar before closing Studio. If Studio has already crashed, the previous values were not saved and you need to restore them yourself in Studio's settings.

After saving your work and closing Studio, `npx.cmd . remove-toolbar` removes only a RobstuRust.rbxmx file whose size and hash match. A modified plugin is left alone.

The `map` and `play` aliases perform a normal launch. The `focus` alias runs Boost.

</details>

## Releases and build provenance

This repository contains source only. Locally compiled binaries are ignored by Git. The npm package is marked `private: true` so it cannot be published to the registry by accident.

The [release workflow](.github/workflows/release.yml) is triggered by a tag that matches the version, such as `v0.1.1`. It calls the Windows tests, rebuilds from a clean checkout, creates attestations for the .exe, the .tgz and SHA256SUMS, verifies them, then creates a GitHub Release. Restrict who can push tags and review workflow changes before each release.

After a release has been published by the workflow, verify and run it as shown below. This does not apply to local preview builds, which have no attestation.

```powershell
$repo = 'FreezyleAlva/RobstuRust'
$tag = 'v0.1.1'
$pkg = 'robsturust-0.1.1.tgz'
gh release download $tag --repo $repo --pattern $pkg --pattern 'robsturust.exe'
if ($LASTEXITCODE) { throw 'Download failed' }
foreach ($file in @($pkg,'robsturust.exe')) {
  gh attestation verify $file --repo $repo --signer-workflow "$repo/.github/workflows/release.yml" --source-ref "refs/tags/$tag" --deny-self-hosted-runners
  if ($LASTEXITCODE) { throw 'Build provenance could not be verified' }
}
npx.cmd --yes ".\$pkg" doctor
```

`--verify` checks that the local hash matches and that the file is a Windows x64 binary. If the binary and its hash are changed together, this check does not prove origin. Use GitHub CLI from outside the package to check the attestation before running a public package.

### Run a release with one command

From a source checkout you have reviewed, use a recent GitHub CLI that is installed in Program Files and signed in. This needs a published release tagged v0.1.1.

```powershell
npx.cmd . --release FreezyleAlva/RobstuRust start
```

This mode needs an internet connection, does not need the Rust toolchain and only runs when you ask for it. GitHub CLI downloads robsturust.exe from GitHub.com. Before use, the binary must pass checks on the repository, the release.yml workflow identity, the tag reference and the GitHub runner. The cache for each repository and version lives in %LOCALAPPDATA%\RobstuRust\releases, on volumes that support hard links. Attestation is checked again on every use. If verification fails, it does not fall back to a local binary. Review the calling source separately, because this command only checks the release executable.

## More documentation

- [Research notes](RESEARCH.md) (Indonesian)
- [QA scenarios](TESTING.md) (Indonesian)
- [Dependency licenses](THIRD_PARTY.md)

## Developer

<img src="assets/logo.svg" width="72" align="left" alt="RobstuRust emblem">

**Freezyle · AlvaStudio**<br>
Roblox developer from Indonesia.<br>
[github.com/FreezyleAlva](https://github.com/FreezyleAlva)

<br clear="left">

RobstuRust is an independent project. It is not affiliated with, sponsored by or endorsed by Roblox Corporation or the Rust Foundation. Roblox and Roblox Studio are trademarks of Roblox Corporation. The images on this page are illustrations, not screenshots.
