# Release

A release is made with [`ci/release.sh`](https://github.com/uraitakahito/callboard/blob/main/ci/release.sh). The steps and the reasons for each (when something fails, rc tags, rolling back, when something sensitive got out) are in the comments at the top of the script (in Japanese).

```sh
ci/release.sh prepare <version>   # raise the version (Cargo.toml, Cargo.lock, the Unreleased section of CHANGELOG.md, the version on the Japanese overview). Merge the diff through a PR
ci/release.sh tag <version>       # create the tag v<version> on origin's main and push it
ci/release.sh check <version>     # wait for the release run and check that the image, latest, the contents list in the release and the book came out
```

- The image is public. Only the release workflow (`.github/workflows/release.yml`) publishes it; never push an image from your own environment. The script only creates the tag.
- Roster members create only the tag with `tag --no-push` and push it with `roster push --tag v<version>`.
- After the release, open a PR in roster that raises `.callboard-version`, and ask a DevOps Engineer member for "Stop, restart and upgrade" in [Startup and operations](run.md) (`check` prints this too).

## What goes into the image

The image goes outside, so what may go into it is fixed, and CI (the job `image` and the release's `check`; both run `ci/check-image.sh`) checks it every time. If even one thing differs, it fails.

| What is checked | Rule | Where it is written |
|---|---|---|
| What goes into the build | Only the named sources (no history, CI settings, tests or local files) | `.dockerignore` |
| Files in the image | Only one binary (`callboard-server`) and the license texts in `/licenses` (7 files). 2 layers | `ci/image-contents.txt` |
| License texts (`/licenses`) | `callboard-server.third-party.txt`, the list of third-party crates (cargo-about generates it from `Cargo.lock` in the build stage); `rust-std-COPYRIGHT.html` for Rust's std and its dependencies (the toolchain's `COPYRIGHT-library.html`); `musl-COPYRIGHT` for the statically linked musl libc; `third-party-holders.txt`, the copyright lines of crates that have neither a LICENSE file nor authors; `i18next-LICENSE` for the vendored script; `network3d-LICENSES.txt` for the bundled script (a copy of the one in `static/vendor/`); and `callboard-LICENSE` for callboard. Every crate whose license text is the standard form has either authors or a copyright line | `about.toml`, `about.hbs`, `licenses/`, `ci/check-licenses.sh` |
| Settings | Only one environment variable, the listen address (the upstream URLs are passed at run time). The only labels are `org.opencontainers.image.source`, `version` and `revision`. The only exposed port is 8080 | The top of `ci/check-image.sh` |
| Strings inside the binary | No home paths, nothing shaped like a mail address, no prefixes of secret keys or tokens. gitleaks is run too (on the source as well) | `ci/scan-binary.sh`, `ci/strings-deny.txt`, `ci/strings-allow.txt` |
| Whether it runs | It starts inside an empty image, refuses an outside Host and writes from a browser (the refusals are in restJson1 form), reaches the released castlist and pagetray images by name, shows the screens (Network too), the CSS and the scripts in line with the CSP rules, makes the license text of the vendored script readable under `/licenses/`, has the Network data path (`/api/network/lanes`) query a real castlist and answer, and ends on the stop signal and can be restarted | `ci/smoke-image.sh <image>` |

- Embedded in the binary are the screen templates, the CSS, the scripts and the tab icon, the vendored i18next (MIT; `static/vendor/`) and the bundled network3d (the 3D library of the Network screen; `vendor/network3d/`). `ci/check-vendor.sh` checks that i18next is identical to the one on npm, and `ci/check-bundle.sh` checks that network3d is identical to what is bundled again from the lock.
- When changing a rule (adding a file, adding an allowed string), change the files above in a PR, where the change can be seen. How to fix the license texts, the musl version, not using secrets in the build, and how the release jobs are split are in the comments of each file (`ci/check-licenses.sh`, `about.toml`, `Containerfile`, `.github/workflows/release.yml`).
