# Startup and operations

Run the release image with Apple Container (the `container` CLI). Publish it only on `127.0.0.1` of the host (the environment that runs callboard); do not open it to the LAN or the internet.

> [!WARNING]
> In roster, **only the DevOps Engineer member** starts, stops, deletes or upgrades the callboard container (`infra.callboard` in the repo's `.claude/roles/config.jsonc` is `tpm`, and commands that match `--name callboard`, `container start callboard`, `container stop callboard` and the like are refused for other members). Other members ask with `roster ask devops`.

| Item | Value |
|---|---|
| image | `ghcr.io/uraitakahito/callboard:latest` (the newest release; each version also has `:v<version>`, and the release has the digest; arm64) |
| container | `callboard` (`127.0.0.1:8803` → 8080 inside; memory is 200 MiB, the lower limit of Apple Container; 1 CPU) |
| URL | `http://127.0.0.1:8803/` from a browser on the host (the Home screen) |
| data | none (no database, no volume) |
| log | `container logs callboard` (stdout only: the startup line, the stop signal, failures to reach an upstream service, and requests the security layer refused; there is no line per request) |

## Settings

Settings are passed as environment variables. They are read once at startup. If a value has the wrong form, callboard prints the reason and does not start.

| Name | Meaning | Default |
|---|---|---|
| `CALLBOARD_LISTEN` | Where to listen | `0.0.0.0:8080` (the image default is fine) |
| `CALLBOARD_CASTLIST_URL` | Where to call castlist | none (required) |
| `CALLBOARD_PAGETRAY_URL` | Where to call pagetray (the message log) | none (required) |
| `CALLBOARD_ARTIFACT_SHELF_URL` | Where to call artifact-shelf (pages and files). **It must be a different server from `CALLBOARD_PAGETRAY_URL`**: callboard does not start when the two values are the same | none (required) |
| `CALLBOARD_FOUR_KEYS_URL` | Where to call four-keys (four development metrics). Read by the four-keys section of the Home screen and by the Four Keys screen (`/four-keys/`). **Optional**: callboard starts without it | none (those two places show that it is not configured, and four-keys is not called) |
| `CALLBOARD_ACTIONS_STOPWATCH_URL` | Where to call actions-stopwatch (a record of how long GitHub Actions runs waited and ran). Adds the CI record to the data of the Network screen (`/graph/network`). **Optional**: callboard starts without it. If it cannot be read within 1 second, the graph is returned without CI | none (no CI record; callboard does not call it) |
| `CALLBOARD_ARTIFACT_SHELF_LINK_URL` | The URL prefix the browser uses to open page bodies and files (links on the Page store screen; it also goes into that screen's CSP). It points at artifact-shelf | `http://127.0.0.1:8801` |
| `CALLBOARD_HEPTASCOPE_LINK_URL` | The URL prefix the browser uses to open heptascope from "Other screens" in the header. Renamed from `CALLBOARD_HEXASCOPE_LINK_URL` in 6.0.0. **callboard does not start when the old name is set** (use the new name; an empty value counts as unset) | `http://127.0.0.1:8804` |
| `CALLBOARD_AUTHZDESK_LINK_URL` | The URL prefix the browser uses to open authzdesk from "Other screens" in the header. Use the same text as authzdesk's `AUTHZDESK_PUBLIC_URL` (mixing `localhost` and `127.0.0.1` breaks its sign-in) | `http://127.0.0.1:8805` |
| `CALLBOARD_EXCHANGES_SINCE` | The time (RFC 3339, like `2026-11-28T08:00:00Z`) from which the message sender (roster) attaches the reply target (`replyTo`). The task screens do not count a request sent before it as waiting for a reply | none (every request is counted) |

- Upstream URLs and link prefixes accept only the form `http://<host>:<port>` (no path, no `https://`).
- **An upstream URL and a link prefix are different things.** callboard calls upstream services from inside its container, so write an upstream URL with the container name on the same network (`127.0.0.1` inside a container is the container itself and does not reach a port on the host). A link is opened by a person in a browser on the host, so write it with a port on `127.0.0.1`.
- callboard does not call heptascope or authzdesk (the header only links to them), so they have link prefixes only.
- callboard sends `Host: 127.0.0.1` to castlist, artifact-shelf, pagetray, four-keys and actions-stopwatch whatever address it connects to (each of them refuses a request whose `Host` is not `127.0.0.1` or `localhost`).
- The startup line (the top of `container logs callboard`) shows the upstream URLs as `castlist=… pagetray=… artifact-shelf=… four-keys=… actions-stopwatch=…` (`four-keys=-` and `actions-stopwatch=-` when they are not set).

## Start

```sh
container image pull ghcr.io/uraitakahito/callboard:latest
container run -d --name callboard -p 127.0.0.1:8803:8080 -m 200M -c 1 -e CALLBOARD_CASTLIST_URL=http://castlist.box:8080 -e CALLBOARD_ARTIFACT_SHELF_URL=http://artifact-shelf.box:8080 -e CALLBOARD_PAGETRAY_URL=http://pagetray.box:8080 ghcr.io/uraitakahito/callboard:latest
```

- castlist is reached by its container name `castlist.box`, artifact-shelf by `artifact-shelf.box` and pagetray by `pagetray.box` (on the default network, the DNS of Apple Container answers names in the domain `box`; a name without the domain is not resolved).
- Where the four-keys container (`four-keys.box`) is running and you want its metrics, add `-e CALLBOARD_FOUR_KEYS_URL=http://four-keys.box:8080` before the image.
- Where the actions-stopwatch container (`actions-stopwatch.box`) is running and you want its CI record, add `-e CALLBOARD_ACTIONS_STOPWATCH_URL=http://actions-stopwatch.box:8809` before the image.

> [!WARNING]
> Always write `127.0.0.1:` in `-p`. `-p 8803:8080` opens the port to the LAN.

## Stop, restart, upgrade

```sh
container stop callboard
container start callboard
```

To upgrade, stop and delete the container, then run the two lines in "Start" (pull `latest` again with `container image pull`, then `container run`). `latest` stays at the version you pulled last, so if you skip the pull, the previous version starts. callboard holds no data, so there is nothing to copy or migrate. To roll back, replace `latest` in the two lines in "Start" with the previous version's `v<version>` and do the same (released versions are in CHANGELOG.md and the releases).

```sh
container stop callboard
container delete callboard
```

- After the host restarts, the container stays stopped. Run `container system start`, then `container start callboard`, and do the checks below. callboard may be started before castlist and pagetray (it starts even when an upstream service does not answer, and the Home screen shows that the service cannot be reached).

## Check

1. `container list` shows `callboard` as `running`.
2. `curl -s http://127.0.0.1:8803/healthz` returns `{"status":"ok","version":"<version>","now":"…"}` (`version` is the version you started). This tells whether callboard itself is alive; it does not call castlist or pagetray.
3. `lsof -nP -iTCP:8803 -sTCP:LISTEN` shows only `127.0.0.1:8803` (a line that starts with `*:` means the port is open to the LAN).
4. Open `http://127.0.0.1:8803/` in a browser. On the Home screen, castlist, artifact-shelf and pagetray all show "Connected" and a version. The four-keys section shows "Connected" and a version when `CALLBOARD_FOUR_KEYS_URL` is set, and "Not configured" when it is not. When four-keys is set, also open `http://127.0.0.1:8803/four-keys/` and see the weekly bars and the repo table with no error about a failed call. When a service shows "Unreachable", read the reason beside it, then the line about the failed upstream call in `container logs callboard` (`upstream=` which service, `api=` the URL called, `error=` the detailed reason; this tells a name that does not resolve from a wrong port).
5. When a screen returns 403, read the `refused` line in `container logs callboard` (`reason="host"` means `Host` is not `127.0.0.1` or `localhost`; `reason="origin"` means a writing request that carries `Origin`).
6. The top line of `container logs callboard` ends with `callboard <version> listen=0.0.0.0:8080 castlist=<URL> pagetray=<URL> artifact-shelf=<URL> four-keys=<URL or -> actions-stopwatch=<URL or ->`.
