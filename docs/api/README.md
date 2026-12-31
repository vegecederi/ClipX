# ClipX API

A local REST API served by the running desktop application: health and application
information, downloads, the library, media operations (conversion, compression and trimming) and
live events.

## Enabling it

The API is off by default. Turn it on in **Settings → API**, which also shows
whether the server is actually running, lets you change the port, copy or regenerate the
token and open the documentation. Changes apply immediately.

The preference is stored as `[api]` in `settings.toml`, inside the ClipX **data** directory:
`%LOCALAPPDATA%\clipx` on Windows and `~/.local/share/clipx` on Linux (not
`~/.config/clipx`). Edit it by hand only while ClipX is closed, including from the tray,
because a running ClipX overwrites the file.

The server only listens on `127.0.0.1`. What it did is recorded in `logs/startup.log` in the
data directory.

## Token

On first start a random token is written to `api-token`, next to `settings.toml`. Use
**Regenerate** in the settings to replace it; the old token stops working immediately.

## Using the examples

The `curl` examples are for a POSIX shell and assume:

```bash
TOKEN=$(cat ~/.local/share/clipx/api-token)
BASE=http://127.0.0.1:8765/api/v1
```

In Windows PowerShell, use `curl.exe` and read the token with
`$(Get-Content $env:LOCALAPPDATA\clipx\api-token)`.

The Python examples need only the standard library. Each one follows this helper:

```python
import json
import os
import urllib.error
import urllib.request
from pathlib import Path

DATA = (
    Path(os.environ["LOCALAPPDATA"]) / "clipx"
    if os.name == "nt"
    else Path.home() / ".local/share/clipx"
)
BASE = "http://127.0.0.1:8765/api/v1"
AUTH = {"Authorization": f"Bearer {(DATA / 'api-token').read_text().strip()}"}


def api(method, path, body=None):
    """Returns (status, JSON). Error answers are returned, not raised."""
    headers = dict(AUTH)
    data = None
    if body is not None:
        headers["Content-Type"] = "application/json"
        data = json.dumps(body).encode()
    request = urllib.request.Request(BASE + path, data, headers, method=method)
    try:
        with urllib.request.urlopen(request, timeout=120) as response:
            return response.status, json.load(response)
    except urllib.error.HTTPError as error:
        return error.code, json.load(error)
```

## Endpoints

| Path | Token | Description |
| --- | --- | --- |
| `GET /api/v1/health` | no | Liveness check |
| `GET /api/v1/info` | yes | Version and platform |
| `GET /api-docs/openapi.json` | no | OpenAPI specification |
| `GET /swagger-ui/` | no | Interactive documentation; use **Authorize** to set the token |

```bash
curl $BASE/health
curl -H "Authorization: Bearer $TOKEN" $BASE/info
```

```python
status, info = api("GET", "/info")
print(status, info["name"], info["semver"], info["os"])
```

## Downloads

All of these need the token. They act on the same queue the application shows: a download
started here appears in the window, and one started in the window can be listed,
cancelled and retried here, with the same `id`.

| Method | Path | Result |
| --- | --- | --- |
| `GET` | `/api/v1/downloads?state=&limit=&offset=` | `{ "items": [...], "total": n }`, newest first |
| `POST` | `/api/v1/downloads` | `201` with the queued download and a `Location` header |
| `GET` | `/api/v1/downloads/{id}` | One download, with progress while transferring |
| `POST` | `/api/v1/downloads/{id}/cancel` | Cancels a queued or running one, or a pending automatic retry |
| `POST` | `/api/v1/downloads/{id}/retry` | Queues a paused, interrupted, failed or cancelled one |

```bash
curl -X POST $BASE/downloads \
  -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"url":"https://www.youtube.com/watch?v=jNQXAC9IVRw","max_height":720}'
```

```bash
curl -H "Authorization: Bearer $TOKEN" "$BASE/downloads?limit=10"
curl -X POST -H "Authorization: Bearer $TOKEN" $BASE/downloads/3/cancel
curl -X POST -H "Authorization: Bearer $TOKEN" $BASE/downloads/3/retry
```

```python
status, page = api("GET", "/downloads?limit=10")
for item in page["items"]:
    print(item["id"], item["state"], item["name"])

# A refusal, to show the error shape: local addresses are never fetched.
status, answer = api("POST", "/downloads", {"url": "http://127.0.0.1/video"})
print(status, answer["error"]["code"])
```

Body fields: `url` (required), `profile_id`, `kind` (`video` or `audio`), `max_height`,
`priority` (`low`, `normal`, `high`) and `playlist` (`true` to download a whole playlist).
Unknown fields are refused. `POST` answers after the media lookup, which can take several
seconds. Errors are `{ "error": { "code", "message" } }` with status `400`, `401`, `403`,
`404`, `405`, `409`, `413`, `415`, `422`, `429`, `503` or `504`. At most
100 downloads requested through the API may be queued or running (`429`).

## Library, history and favorites

The library is the list of download records, the same ids as `/api/v1/downloads`. History
and favorites are views of it, with the same rules as the pages of the application, and
changes show up in the window at once. No endpoint deletes or moves a file.

| Method | Path | Result |
| --- | --- | --- |
| `GET` | `/api/v1/library` | Every record |
| `GET` | `/api/v1/library/{id}` | One record |
| `GET` | `/api/v1/history` | Completed, failed and cancelled records still listed in the history |
| `GET` | `/api/v1/history/{id}` | One history record |
| `DELETE` | `/api/v1/history/{id}` | Removes it from the history; the library record and file stay |
| `GET` | `/api/v1/favorites` | Favorite records |
| `PUT` | `/api/v1/favorites/{id}` | Marks a completed download, whose file exists |
| `DELETE` | `/api/v1/favorites/{id}` | Removes the mark |

Lists answer `{ "items": [...], "total": n }`, where `total` counts every match.

| Parameter | Meaning |
| --- | --- |
| `q` | Part of the name, ignoring case |
| `media_type` | `video`, `audio`, `playlist` or `other` |
| `format` | File extension, such as `mp4` |
| `state` | A download state; `failed` includes `interrupted` |
| `platform`, `resolution` | Exact platform name; exact video height |
| `period` | History only: `today`, `yesterday`, `last7days`, `last30days`, `earlier` |
| `sort`, `order` | `added`, `name`, `size` or `duration`; `desc` (default) or `asc` |
| `limit`, `offset` | Page size from 1 to 500 (100 by default) and first item |

```bash
curl -H "Authorization: Bearer $TOKEN" "$BASE/library?q=concert&media_type=video&sort=size&limit=20"
curl -H "Authorization: Bearer $TOKEN" "$BASE/history?period=last7days"
curl -H "Authorization: Bearer $TOKEN" $BASE/favorites
curl -X PUT -H "Authorization: Bearer $TOKEN" $BASE/favorites/1
curl -X DELETE -H "Authorization: Bearer $TOKEN" $BASE/favorites/1
curl -X DELETE -H "Authorization: Bearer $TOKEN" $BASE/history/2
```

```python
status, page = api("GET", "/library?sort=name&order=asc")
print(page["total"], [item["name"] for item in page["items"]])

status, record = api("PUT", "/favorites/1")
print(status, record.get("favorite"))
```

## Media operations

Conversions and compressions join the same queues as the Converter and Compressor pages,
so they appear in the window, and files added there are listed here. Trims requested
through the API are listed below the Trimmer's timeline; the page's own exports are not
part of the API.

| Method | Path | Result |
| --- | --- | --- |
| `POST` | `/api/v1/media/conversions` | `202` with the operation and a `Location` header |
| `POST` | `/api/v1/media/compressions` | `202` |
| `POST` | `/api/v1/media/trims` | `202` |
| `GET` | `/api/v1/media/operations?type=&state=` | `{ "items": [...], "total": n }` |
| `GET` | `/api/v1/media/operations/{id}` | One operation |
| `POST` | `/api/v1/media/operations/{id}/cancel` | Cancels a pending, queued or running one |

An id is `convert-1`, `compress-2` or `trim-3`. Like the pages themselves, operations are
kept in memory: ids start over when ClipX restarts.

```bash
curl -X POST $BASE/media/conversions \
  -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d "{\"input\":\"$HOME/Documents/ClipX/video.mp4\",\"format\":\"mp3\"}"

curl -X POST $BASE/media/compressions \
  -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d "{\"input\":\"$HOME/Documents/ClipX/video.mp4\",\"mode\":\"balanced\"}"

curl -X POST $BASE/media/trims \
  -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d "{\"input\":\"$HOME/Documents/ClipX/video.mp4\",\"start\":1,\"end\":3,\"method\":\"lossless\"}"

curl -H "Authorization: Bearer $TOKEN" "$BASE/media/operations?type=trim"
```

```python
import time

source = str(Path.home() / "Documents/ClipX/video.mp4")
status, operation = api(
    "POST", "/media/trims", {"input": source, "start": 0, "end": 2, "name": "intro"}
)
print(status, operation.get("id") or operation["error"]["code"])
while status < 300 and operation["state"] in ("queued", "running"):
    time.sleep(0.5)
    status, operation = api("GET", f"/media/operations/{operation['id']}")
print(operation.get("state"), operation.get("output"))
# To stop one early: api("POST", f"/media/operations/{operation['id']}/cancel")
```

Every option is a fixed choice, listed per field in the OpenAPI schemas; unknown fields
are refused and FFmpeg arguments cannot be passed.

### Which files can be processed

`input` must be an absolute path to a video or audio file that is either:

- inside the ClipX folder (`Documents/ClipX`), the download folder, or the Converter,
  Compressor or Trimmer output folder;
- a file ClipX downloaded; or
- inside a folder authorized in **Settings → API → Authorized folders**.

The same list is `api_media_folders` in `settings.toml`. A whole drive or `/` grants
nothing. Symbolic links, Windows junctions and `..` are resolved before the check. On
Windows, a network path is only followed to a share that one of those folders is on.
Playlists (M3U, ffconcat, DASH) are refused, because they make FFmpeg open other files and
addresses. A missing file and a forbidden one both answer `403`.

Output always goes to the tool's configured folder, under a free name: nothing is
overwritten. Only trims accept a `name`. A file can have one unfinished conversion and one
compression at a time (`409`), and at most 32 operations may be unfinished.

## Events

`GET /api/v1/events` streams download and media changes as
[Server-Sent Events](https://developer.mozilla.org/en-US/docs/Web/API/Server-sent_events).
It needs the token like every operational endpoint, so the browser's `EventSource`, which
cannot send headers, is not a supported client.

| Parameter | Meaning |
| --- | --- |
| `id` | Only these downloads: `id=3` or `id=3,5` (at most 100). Unknown ids give `404`. |
| `operation` | Only these media operations: `operation=convert-1,trim-2`. |
| `interval_ms` | Minimum time between `progress` events of one download: 100 to 10000, default 500. |

```text
event: progress
data: {"type":"progress","resource":"download","id":3,"operation_id":null,"timestamp_ms":1798628400000,"download":{...},"operation":null}
```

`type` repeats the event name and `timestamp_ms` is Unix time in milliseconds. `resource`
says what changed: for `download`, `id` and `download` are set (the shape of
`GET /api/v1/downloads/{id}`); for `operation`, `operation_id` and `operation` are set.
Without filters the stream carries both; filtering by `id`, `operation` or both limits it
to what was named.

| Event | When |
| --- | --- |
| `snapshot` | Current state of each filtered download, on connection and after `resync` |
| `created` | A download was added, by the API or by the application |
| `progress` | Transfer progress; intermediate samples are dropped |
| `state_changed` | Queued, downloading, processing, paused or interrupted |
| `completed`, `cancelled`, `failed` | The download ended; `download.error` explains a failure |
| `removed` | The record was deleted from the library; `download` is null |
| `favorite_added`, `favorite_removed` | The favorite mark changed |
| `history_removed` | Removed from the history; the record stays |
| `updated` | The name, the file or its availability changed |
| `resync` | The client read too slowly and events were discarded; `resource` and ids are null |

A comment line is sent every 15 seconds of silence. There is no replay: after
reconnecting, reload `GET /api/v1/downloads`, or filter by `id` to receive a snapshot. At
most 16 streams can be open (`429` beyond that). The server closes them when the API is
turned off or the token is regenerated.

### curl

```bash
curl -N -H "Authorization: Bearer $TOKEN" $BASE/events
```

On Windows (PowerShell):

```powershell
curl.exe -N http://127.0.0.1:8765/api/v1/events -H "Authorization: Bearer $(Get-Content $env:LOCALAPPDATA\clipx\api-token)"
```

### Python

Follows download 3 until it ends:

```python
# The timeout is longer than the heartbeat, so it only fires on a dead connection.
request = urllib.request.Request(BASE + "/events?id=3", headers=AUTH)
with urllib.request.urlopen(request, timeout=60) as stream:
    for line in stream:
        if not line.startswith(b"data:"):
            continue
        event = json.loads(line[5:])
        download = event["download"]
        if download is None:
            print(event["type"])
            if event["type"] == "removed":
                break
            continue
        progress = download["progress"]
        percent = f" {progress['percent']:.1f}%" if progress else ""
        print(event["type"], download["state"] + percent)
        if download["state"] in ("completed", "cancelled", "failed"):
            break
```

## Security

- The server listens on `127.0.0.1` only and is off by default. Do not publish the port
  through a reverse proxy, tunnel or container mapping: there is no TLS and a single token
  grants everything the API can do.
- The token is 256 random bits. On Linux the file is readable by your user only; on
  Windows it inherits the permissions of your profile folder. **Regenerate** revokes it at
  once and closes open event streams. Programs running as your user can read the file.
- `Host` must be a loopback name and `Origin`, when sent, the server itself. No CORS
  headers are sent. This blocks web pages and DNS rebinding.
- Downloads only reach public addresses: the URL is checked, and yt-dlp and the thumbnail
  fetch go through a filtering proxy inside ClipX that checks every connection, redirects
  included.
- At most 64 connections, 16 event streams, 2 media lookups and 8 KiB per request body.
- Authorize the narrowest media folders that work.

## Limitations

- **Your own proxy:** if a proxy is set in ClipX, API downloads use it instead of the
  filtering proxy, so what they can reach is that proxy's policy. Proxy environment
  variables are ignored by API downloads when no proxy is set in ClipX.
- **Other protocols:** a site that hands out RTMP, RTSP or MMS streams is fetched by tools
  that do not use HTTP proxies, so those connections are not filtered.
- **Local programs:** another program running as your user can swap a file between the
  check and FFmpeg reading it, or hold connections open. It already has your access.
- **Identifiers:** operation ids start over on restart. A download id can be reused after
  the newest record is deleted in the application and ClipX restarts.
- **Responses** contain file paths and download URLs, including ones added in the
  application, and error messages from yt-dlp and FFmpeg. Known credentials are redacted,
  but treat answers as private.
- Finished conversions and compressions stay listed until removed in the application.
- Quitting ClipX cancels unfinished operations without asking.

## What the API will not do

- Choose folders, file names or yt-dlp and FFmpeg arguments. These come from your download
  profiles and tool settings.
- Delete, move or overwrite files, or run queries on the database.
- Fetch addresses on this computer or the local network. URLs need a public host name or
  address on the default port, without credentials.
- Use yt-dlp's generic extractor. Only supported sites work, so a direct link to a media
  file is refused even though the application itself accepts it.
- Answer web pages from other origins.
