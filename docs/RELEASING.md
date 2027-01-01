# Releasing a version

A release gives people a fixed version to install and report bugs against, instead of whatever `main` holds that day.

1. Check that the newest commit on `main` passed its tests (the green check next to it on GitHub; `.github/workflows/tests.yml`).
2. Pick the next version number: `v0.1.0` for the first, then raise the last number for fixes, the middle one for new features.
3. On GitHub: **Releases > Draft a new release**, type the number as a new tag on `main`, press **Generate release notes**, then **Publish release**. Or on a PC with `gh`: `gh release create v0.1.0 --target main --generate-notes`.

There is no file to attach. From then on the install line in the README gives everyone this release instead of `main` (a draft or a pre-release doesn't count), so a fix on `main` reaches people with the next release.

To take a release back, delete it on the Releases page, then delete its tag (`git push origin :refs/tags/v0.1.0`). The install line then gives the release before it, or `main` when there is none.
