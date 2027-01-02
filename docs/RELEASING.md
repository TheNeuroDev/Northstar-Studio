# Releasing a version

A release gives people a fixed version to install and report bugs against, instead of whatever `main` holds that day.

## Once: the key that signs releases

Every release gets a list of its files, signed with a key only the owner has. The install line refuses a release whose list is not signed with it. So a file that someone swapped on GitHub is thrown away, also by someone who got into the repo for an hour.

1. On the owner's own PC, in the repo folder: `powershell -ExecutionPolicy Bypass -File scripts\release-list.ps1 key -Out northstar-release-key.xml`
2. It prints the public half, one long line. Write it into `get.ps1`, between the quotes of `$Signer = ''`, and merge that.
3. Store the text of `northstar-release-key.xml` as the repository secret `NORTHSTAR_RELEASE_KEY` (GitHub: Settings > Secrets and variables > Actions).
4. Keep one copy of the file away from the PC (a USB stick in a drawer), then delete it on the PC. Whoever has it can sign a release as Northstar. If it is lost, make a new key and write its public half into `get.ps1`: older releases then no longer install with the line.

Until step 2 is merged, the install line asks for no list and works as before.

## Each release

1. Check that the newest commit on `main` passed its tests (the green check next to it on GitHub).
2. Pick the next version number: `v0.1.0` for the first, then raise the last number for fixes, the middle one for new features.
3. On GitHub: **Releases > Draft a new release**, type the number as a new tag on `main`, press **Generate release notes**, tick **Set as a pre-release**, then **Publish release**. Or on a PC with `gh`: `gh release create v0.1.0 --target main --generate-notes --prerelease`.
4. Wait for the run "Release files" (Actions tab, about ten minutes). It builds `northstar.exe` from the tag, writes `release.json` (the name, size and SHA-256 of each file), signs it, checks it the way the install line will, and attaches three files to the release: `northstar-windows-x64.exe`, `release.json`, `release.json.sig`.
5. When that run is green: edit the release, untick **Set as a pre-release**, tick **Set as the latest release**, save. From that moment the install line in the README gives everyone this release.

Why the pre-release first: the install line takes the newest release that is not a pre-release or a draft. A release that became the newest before its signed list was attached would be refused by the line, and nobody could install until the run finished.

If the run fails, nothing is attached and the release stays a pre-release, so the install line never sees it. Read the run's last lines: a missing or wrong key says so in plain words.

To take a release back, delete it on the Releases page, then delete its tag (`git push origin :refs/tags/v0.1.0`). The install line then gives the release before it, or `main` when there is none.
