# Releasing a version

A release gives people a fixed version to download and report bugs against, instead of whatever `main` holds that day.

1. Check that the newest commit on `main` passed its tests (the green check next to it on GitHub; `.github/workflows/tests.yml`).
2. Pick the next version number: `v0.1.0` for the first, then raise the last number for fixes, the middle one for new features.
3. Tag that commit and push the tag (on a PC with the repo):

   ```
   git checkout main
   git pull
   git tag v0.1.0
   git push origin v0.1.0
   ```

4. `.github/workflows/release.yml` then publishes the release by itself, in about a minute: `northstar-studio-v0.1.0.zip` (the repo at that tag) and `SHA256SUMS.txt`, with GitHub's list of the pull requests merged since the last tag as its notes. Edit the notes on the release page if you want to add anything.

To check a download in PowerShell: `(Get-FileHash .\northstar-studio-v0.1.0.zip).Hash` must match the line in `SHA256SUMS.txt` (the same letters, any case).

A tag that doesn't start with `v` and a digit is refused. To take a release back, delete it on the Releases page, then delete its tag (`git push origin :refs/tags/v0.1.0`).
