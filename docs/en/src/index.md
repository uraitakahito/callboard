# callboard

> [!WARNING]
> **This repository is deprecated.** No new features will be added. Its successor is [lightboard](https://github.com/uraitakahito/lightboard) (the screen server moved from callboard to lightboard on 2026-12-24).

[日本語](../index.html)

callboard is a server that brings together the screens of [castlist](https://github.com/uraitakahito/castlist) (session ledger), [artifact-shelf](https://github.com/uraitakahito/artifact-shelf) (page store), [pagetray](https://github.com/uraitakahito/pagetray) (message log) and, optionally, [four-keys](https://github.com/uraitakahito/four-keys) (four development metrics).

- callboard owns the screens. It uses castlist, artifact-shelf, pagetray and four-keys through their APIs. The shape of each API is set by the Smithy definition in its own repo, and callboard calls it with a client generated from that definition.
- callboard holds no data (no database, no volume). Nothing is lost when it is stopped or restarted.
- The server builds the HTML of each screen and returns it. Screens are shown in Japanese and English.

This English edition is a translation of the Japanese edition, which is the source of truth. If the two differ, go by the Japanese edition.

- [Startup and operations](run.md): settings, how to start and stop callboard, and how to check it
- [Screens](ui.md): the rules of each screen and the language of the screen text
- [Release](release.md): how a version is released and what goes into the image
- [Development](development.md): tools, layout, definitions and generated code, tests

## Screens

| Path | Screen | Reads from |
|---|---|---|
| `/` | Home. Whether each upstream service is alive and its version, with links to each screen | castlist, artifact-shelf, pagetray and four-keys (actions-stopwatch is not asked) |
| `/graph/network` | Network. Shows how members launched one another, in 3D. A session panel and an issue panel beside the graph | castlist (the message count in the issue panel comes from pagetray, and the CI bands from actions-stopwatch) |
| `/usage/` | Usage. Tables of the token counts and estimated cost of sessions | castlist |
| `/messages` | Message log | pagetray |
| `/messages/tasks` | Messages by task. Groups the message log by issue | pagetray |
| `/messages/tasks/{key}` | Thread of one issue. Lays out its messages as round trips from request to reply | pagetray |
| `/pages/` | Page store | artifact-shelf |
| `/four-keys/` | Four Keys. Four development metrics (deployment frequency, lead time for changes, change failure rate, time to restore) | four-keys and castlist |

The old paths of removed screens (the session list `/actors/`, the profile `/actors/{id}` and the timeline `/graph/timeline`) redirect to the Network screen.

## Startup and operations

Run the release image with Apple Container (the `container` CLI) and publish it only on `127.0.0.1:8803` of the host. Pass the upstream services as environment variables.

| Environment variable | Upstream service | Required |
|---|---|---|
| `CALLBOARD_CASTLIST_URL` | castlist | yes |
| `CALLBOARD_ARTIFACT_SHELF_URL` | artifact-shelf | yes |
| `CALLBOARD_PAGETRAY_URL` | pagetray | yes |
| `CALLBOARD_FOUR_KEYS_URL` | four-keys | optional |
| `CALLBOARD_ACTIONS_STOPWATCH_URL` | actions-stopwatch | optional |

The command, the other settings and how to check the result are in [Startup and operations](run.md).

## Security

callboard has the same security rules at its entrance as castlist and pagetray.

- It cannot be reached from outside the host (the environment that runs callboard): it is published only on `127.0.0.1`. A request whose `Host` is not `127.0.0.1` or `localhost`, and a writing request that carries `Origin`, gets 403. This refuses reads and writes from other pages open in the browser.
- Screen responses carry a Content-Security-Policy that allows only the scripts and styles callboard itself serves (inline scripts and styles are refused too; forms can post only to callboard itself). The external libraries (i18next for the screen text, and network3d, a bundle of three.js, 3d-force-graph and others that draws the 3D graph; MIT, ISC, BSD-3-Clause and Apache-2.0) are not loaded from a CDN. CI checks that they match the npm packages (i18next) or a rebuild from the lock file (network3d), and callboard serves them itself.
- The server writes the screens in Japanese, and i18next in the browser swaps in English. With JavaScript off, every screen except the Network graph can still be read in Japanese.
- One request may take up to 5 seconds (503 after that), and a body may be up to 2 MiB (16 MiB on the file upload path only; 413 above that).
- Headers that came from the browser (`Origin`, `Cookie` and others) are not passed to castlist and pagetray. callboard calls them with `Host: 127.0.0.1`. Only the language is passed on, normalized to `ja` or `en`, in `Accept-Language`.
- In roster, only the DevOps Engineer member starts, stops or upgrades the container (see [Startup and operations](run.md)).

## License

MIT ([LICENSE](https://github.com/uraitakahito/callboard/blob/main/LICENSE)). Licenses of the bundled third-party code:

- i18next (translation of the screen text): MIT ([static/vendor/i18next-LICENSE](https://github.com/uraitakahito/callboard/blob/main/static/vendor/i18next-LICENSE); its origin is recorded in [static/vendor/SOURCES.md](https://github.com/uraitakahito/callboard/blob/main/static/vendor/SOURCES.md))
- network3d (a bundle of the 3D libraries for the Network graph): made of MIT, ISC, BSD-3-Clause and Apache-2.0 packages ([static/vendor/network3d-LICENSES.txt](https://github.com/uraitakahito/callboard/blob/main/static/vendor/network3d-LICENSES.txt); the bundle source is [vendor/network3d/](https://github.com/uraitakahito/callboard/tree/main/vendor/network3d))
