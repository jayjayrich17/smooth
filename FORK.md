# Smooth with NVIDIA tray support

This Windows fork follows [fursonek/smooth](https://github.com/fursonek/smooth). It checks for separate NVIDIA tray windows even when they share one process. If an icon is missing, Smooth can use the Windows notification cache and activate the matching Explorer button. Live NVIDIA notifications take priority.

Open the tray icon list in Smooth and pin NVIDIA Settings, Manage Display mode and NVIDIA GPU Activity. The fallback requires Windows 11, the matching NVIDIA components and cached artwork. It recognizes English Windows tray labels. Explorer's overflow can appear briefly on first use. The fallback supports the default action only.

## Updates

[Sync Smooth upstream](https://github.com/jayjayrich17/smooth/actions/workflows/sync-smooth.yml) checks upstream main daily at 08:17 UTC. Use Run workflow on main for a manual check or a fresh Windows x64 build. Download the smooth-nvidia-x64 artifact from a successful run. Extract smooth.exe, quit Smooth and replace the old executable to install it.

The workflow tests and builds the merge on Windows with read-only permissions. A separate job pushes the same tested tree without force. Merge conflicts, changes to workflow files, missing NVIDIA integration, test failures and build failures stop the sync. Inspect the failed run, resolve the changes on a branch and review them before merging. Never discard the fork's commits to sync.

[Publish Smooth builds](https://github.com/jayjayrich17/smooth/actions/workflows/publish-smooth.yml) checks at 09:37 UTC for the latest stable upstream tag. Once that version has merged, it tests and builds both architectures and publishes [Windows executables and SHA-256 checksums](https://github.com/jayjayrich17/smooth/releases/latest). Existing releases are never overwritten. Development commits stay in Actions. The in-app updater accepts only releases published by this fork. Publishing does not install a build on your PC. If GitHub pauses scheduled runs, re-enable the workflow in Actions.

The original project's documentation and license are in README.md and LICENSE.
