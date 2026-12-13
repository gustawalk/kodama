<p align="center">
  <img src="src-tauri/icons/128x128.png" width="80" alt="Kodama icon" />
</p>

<h1 align="center">Kodama</h1>

Kodama is a local-first desktop API client for saving and running REST,
WebSocket, and Socket.IO requests. It uses a React web interface in a Tauri 2
desktop window. HTTP requests and JavaScript scripts run in Rust, outside the
WebView.

![Kodama JSON request and bottom-docked response](assets/screenshots/workspace.png)

The response can sit below the editor or on the right, and both layouts are resizable.

![Kodama with a right-docked response](assets/screenshots/response-right.png)

Test live WebSocket and Socket.IO events, save reusable messages, and schedule recurring events with an Auto tag in the log.

![Kodama Socket.IO events and recurring messages](assets/screenshots/socket-events.png)

## Quick start

Requirements: Bun, Rust, and the
[Tauri 2 system prerequisites](https://v2.tauri.app/start/prerequisites/) for
your operating system.

```sh
bun install
bun run tauri dev
```

New installations start with an empty workspace. To try the optional example API,
run this in another terminal:

```sh
bun run demo:server
```

Import [demo-openapi.json](examples/demo-openapi.json) from **Settings → Import OpenAPI (new collection)**
or create a linked collection from that file. In Kodama, run **Login** and then
**Protected route**. Login's post-response
script saves the returned token to `_.TOKEN`; Protected route uses
`Bearer {{_.TOKEN}}`. Run Login again to replace the token without editing
Protected route. The demo server listens only on `127.0.0.1:8787` and accepts
`demo` / `demo`.

The demo also has account creation, search, pagination, update, and deletion;
token logout; JSON and header echo; cookie inspection; and selectable HTTP
statuses. The server
also serves it at `http://127.0.0.1:8787/openapi.json`. The imported Login route
includes a `x-kodama-post-response` script to save `_.TOKEN`; review and trust
that script once, then run Login. Protected routes import with Bearer
`{{_.TOKEN}}` already configured. Accounts and tokens exist only in server memory
and reset on restart. No demo requests or account data are written to disk by
the example server.

To try upload progress, create a 64 MiB sample with `dd if=/dev/zero of=/tmp/kodama-demo-upload.bin bs=1048576 count=64`
on Linux or macOS. Send it with **Body → Binary file** to
`POST http://127.0.0.1:8787/diagnostics/upload`. The demo paces the request so it
takes about 10 seconds.

To try live sockets, import [demo-chat.kodama.json](examples/demo-chat.kodama.json)
from **Settings → Import & export** and choose **Merge**. It adds two saved chat
requests. Open either one, click **Connect**, then **Send event**. Open the
other request in another tab to see messages move between WebSocket and
Socket.IO. Use **Saved messages** to try the included chat examples. Use
**Save as new** to name a new preset, or **Update** to replace the selected preset
with your edits. You can also open another Kodama window. The WebSocket endpoint is
`ws://127.0.0.1:8787/chat/ws`; the Socket.IO server is
`http://127.0.0.1:8787` with namespace `/chat` and event `chat:send`.
The chat runs only in server memory and accepts `{ "name": "You", "text": "Hello" }`.

### Recurring socket messages

Open **Auto sender** in a WebSocket or Socket.IO request and choose **Add recurring message**. Set a name, interval in seconds, and JSON or text payload; Socket.IO also takes an event name. Enable the message to start repeating after the first interval on each connection. Multiple schedules run independently, including while switching tabs or minimizing Kodama. Disconnecting or closing the tab stops them. A send error suspends that schedule until its settings change or you reconnect. Automatic entries in the event log show an **Auto** tag and the schedule name.

Socket.IO **Auth JSON** uses the same code editor and variable suggestions as message payloads. For example, use `{"token":"{{TOKEN}}"}` to resolve a token when connecting.

For a production build on the current host:

```sh
bun run tauri build
```

## Download desktop builds

Download the latest Windows NSIS installer (`.exe`), macOS disk image (`.dmg`),
or Linux package (`.deb` or AppImage) from [GitHub Releases](https://github.com/gustawalk/kodama/releases).

On 64-bit Ubuntu (Intel or AMD), download the `_amd64.deb` file and install it
with `sudo apt install ./Kodama_<version>_amd64.deb`, replacing `<version>` with
the version in the downloaded filename.

Version tags trigger the release workflow, which publishes these downloads and
an updater manifest with signed update artifacts. A manual run of **Actions →
Build and release desktop application** creates temporary workflow artifacts
without publishing a release.

## Features

- Collections, folders, saved requests, tabs, search, duplication, context-menu renaming, pointer drag ordering with edge scrolling,
  and expandable session history with URL, timestamp, size, and response access.
- HTTP methods, `:id` path parameters, URL and query parameters, enabled headers, Basic and Bearer
  auth, JSON/text bodies, URL-encoded forms, raw binary uploads, and multipart text and file fields.
  File uploads stream from disk and display progress and estimated time remaining.
- Saved WebSocket and Socket.IO requests with live connection status, JSON or text
  messages, a timestamped event log, headers, auth, Socket.IO path and namespace,
  saved messages, and native recurring message schedules. Each open tab keeps its connection until you disconnect
  or close the tab. Socket messages support the same `{{...}}` variables as HTTP.
- Response status, headers, formatted JSON with line numbers, text, timing, size, and binary
  download. Dock the resizable response below or beside the editor, navigate search matches,
  copy response text, and inspect session cookies.
- Per-request timeout (30 seconds by default, or set it to `0` for no timeout),
  up to ten redirects, and normal TLS certificate verification.
- Pre-request and post-response JavaScript scripts with limited APIs and runtime
  variables.
- Environments, collection variables, global defaults, and an editable runtime
  variable inspector. Response headers can be saved to runtime variables from
  the Headers response tab.
- Variable suggestions appear while typing `{{...}}`; ten are visible before
  scrolling. Hover a suggestion or variable to see its value.
- JSON is the default body mode for new requests. The body and script editors
  use CodeMirror for syntax highlighting, indentation with Tab, and JSON
  diagnostics and selectable variable references. Empty JSON bodies send no body.
  Use **Format JSON** to pretty-print.
- Versioned Kodama JSON import/export with merge or replace. Imported scripts
  remain disabled until individually trusted.
- Import common cURL commands and copy a saved request as cURL. Import OpenAPI
  3 or Swagger 2 JSON/YAML to create requests with paths, parameters, headers, and
  example request bodies. In **Settings → Import & export**, choose whether
  imported request names use operation summaries or route paths such as
  `/accounts/:id`, and whether imported URLs retain the document protocol or use
  HTTP/HTTPS. These choices also apply to linked source syncs.
- Link a collection to an OpenAPI JSON, YAML, JavaScript, or TypeScript source file in
  **Settings → Collection sync**. Kodama checks the file every ten seconds while open.
  **Create collection from file** creates a collection named from the document
  title and links it in one step, including in an empty workspace.
  Normal sync adds routes and updates untouched imported fields while keeping
  local edits. **Replace collection** restores the whole collection from the
  current source file after confirmation. Internal and relative local JSON/YAML
  `$ref` files beneath the selected source directory are supported and checked
  for changes with the source. If one route has a broken reference, Kodama imports
  the valid routes and shows a report of the skipped items.
- A session cookie jar carries cookies between requests and can be cleared from
  the response Cookies tab.
- Local autosave, light/dark themes, saved folder expansion per workspace, and
  request tabs that reopen after a restart with their order and active tab.
  Pinned tabs also reopen; closing a pinned tab removes its pin. Press
  Ctrl/Cmd+Enter to send and Ctrl/Cmd+S to save. With a request selected,
  F2 renames it, Delete removes it, and Ctrl/Cmd+D duplicates it.

## Updates and releases

Kodama checks GitHub Releases for signed updates when the desktop app starts.
Settings > General shows the installed version and lets you check again. A new
version is installed only after you review its release notes and confirm.
Use **View patch notes** in Settings > General to revisit notes for this and earlier versions.
The release workflow builds Windows NSIS, macOS, and Linux `.deb` and AppImage
downloads, publishes `updater.json` with release notes, and deletes temporary
workflow artifacts after publication. Configure the repository secrets
`KODAMA_TAURI_SIGNING_PRIVATE_KEY` and
`KODAMA_TAURI_SIGNING_PRIVATE_KEY_PASSWORD` before pushing a version tag.
Keep the private key and password backed up outside the repository. Each tag
needs matching versions in `package.json`, `src-tauri/Cargo.toml`, and
`src-tauri/tauri.conf.json`, plus a `docs/releases/vX.Y.Z.md` notes file.
The release workflow embeds the matching file from [docs/releases](docs/releases/README.md)
in the updater manifest.

## Variables and scripts

The exact reference syntax is `{{NAME}}` in URL, query, headers, auth fields,
and body. `{{_.TOKEN}}` refers specifically to the runtime/session scope. A
missing reference blocks the request. For unqualified names, precedence is
**runtime > active environment > collection > default**.

Scripts are JavaScript evaluated in a separate Boa engine in Rust. They do not
have browser, filesystem, or network APIs. Each script gets:

- `_`: mutable object containing resolved variables. Changed properties become
  runtime variables only if the script finishes successfully.
- `request`: mutable request object. Pre-request changes are used for the
  outgoing request.
- `response` (post-response only): `status`, `headers`, `text()`, `json()`, and
  `header(name)` for case insensitive response header lookup.

Example post-response script:

```js
_.TOKEN = response.json().token;
_.NEXT = response.header("X-Next-Token");
```

Use `:id` in a URL path, such as `/products/:id`, to create a Path parameters
field in the Params tab. Kodama URL encodes its value before sending. Query
parameters remain separate rows in the same tab. For generated sample data,
use `{{$random.uuid}}`, `{{$random.firstName}}`, `{{$random.lastName}}`,
`{{$random.fullName}}`, `{{$random.email}}`, `{{$random.username}}`,
`{{$random.integer}}`, or `{{$random.boolean}}` in request fields. Values are
generated for each send and can be combined with ordinary variables.
The shorter form `{{random.uuid}}` also works. Type `{rand` in a request field
to see the generators in autocomplete.

The request flow is: choose scopes, run pre-request script, interpolate all
fields, validate, send, run post-response script, then commit staged runtime
changes. If a script fails, its writes are discarded and an error appears in the
response area. Scripts are limited to 64 KiB of source, 100,000 loop iterations,
128 recursion levels, and 1 MiB of response body passed to a post-response
script. This is Kodama's own script API; Postman script compatibility is not
implied.

## Import, export, and local data

Kodama JSON version 1 is the canonical local format. Exports include UUIDs,
collections, folders, requests, variables, environments, auth configuration, and
scripts. To move the login workflow to another computer, export, import, review
and trust the imported Login script, then run Login to populate the new
session's `_.TOKEN`.

Runtime variables are session-only and are never exported. Values marked
**Secret** are masked in the editor until revealed, but persist in the local
workspace file across restarts. Literal Basic passwords, Bearer tokens, and
Authorization/Cookie header values also persist locally. Local data is stored
as plain JSON in your user profile; on Unix, Kodama restricts its app-data
directory to your user and the workspace file to mode `0600`.

Exports omit marked secret values and literal Basic passwords, Bearer tokens,
and Authorization/Cookie header values. These values must be entered after
importing on another computer.
Variable references in those fields are preserved. Other request text and
scripts can contain user-entered sensitive content and are exported as written,
so inspect a file before sharing it.

Kodama stores all local workspaces in Tauri's per-user app-data directory as
`kodama.json`. Use the workspace name beside the logo to create, switch, rename,
or delete project workspaces. Each workspace has its own collections, requests,
environments, and variables. Switching clears session runtime variables,
history, and cookies. Existing single-workspace files migrate automatically
into the first workspace. Import and export apply to the selected workspace.
Writes use a temporary file and rename. Import validates the format version
and UUIDs. Merge keeps current data when UUIDs collide; Replace uses the
imported workspace. Imported scripts never execute during import.

Source-linked collections store the selected file path locally. Exported
workspaces omit source links and paths; link the source again after importing
on another computer. JavaScript and TypeScript files are parsed as data without
executing their imports or helper functions. A static exported OpenAPI object
is supported; dynamic references such as `env.PORT` become editable collection
variables (for example, `{{PORT}}`). Functions that build the document at
runtime are not evaluated.

## Current limits

Kodama supports HTTP/HTTPS, WebSocket, and Socket.IO. GraphQL, gRPC, cloud sync,
Postman file compatibility, and proxy settings are outside the current scope.
The cookie jar and request history last for the app session.
The script engine has
operation/size limits but no hard wall-clock kill for every possible JavaScript
expression. The release workflow builds on Windows, macOS, and Linux hosts.
Local builds require the Tauri prerequisites for the current host.

## Development checks

```sh
bun run build
cd src-tauri && cargo test --lib && cargo check
```

The Rust tests cover variable precedence, unresolved runtime references, script
success/failure and loop limits, export round trip, and the login → protected
request workflow against a local HTTP server.
