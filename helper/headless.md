# Standalone Quick Share endpoint

The GPLv3 headless program in this workspace is built and packaged together with rfquickshare.exe.
It uses the original Rust networking core with a modified front end. See NOTICE.md at the root for provenance.
Use tools/Build.ps1 from the parent workspace. No manual helper registration is needed.
The helper reads commands from the parent over stdin and exits on EOF.
The maximum frame length is 8 MiB including the newline. A peer can report scanned=true after a QR scan.
Progress can include the pairing PIN. Scanning does not automatically transfer files.

## JSON Lines protocol 2

The endpoint takes one UTF-8 JSON object per line on stdin and emits one
UTF-8 JSON object per line on stdout. Logs use stderr. It sends
`{"event":"ready","version":2}` after startup. The client must wait for that
event and confirm the version before sending commands. There is also a
`--protocol-version` command-line flag that prints the integer and exits
without opening a network listener.

- `discover` starts finding peers and emits `peer` and `qr` events. A peer
  has an opaque `id`, a display `name`, and `present`. The QR's `rows`
  encode its dark modules as `1`. The renderer supplies the quiet zone.
  `stop_discovery` stops the search.
- `receive` takes an absolute local `folder` and an optional boolean `always`.
  Omit it or send false for a fresh ten-minute window. True keeps the receiver
  visible until stopped. The acknowledgement includes the folder and `always`.
  To change the duration, send another `receive`. The current session and open
  offers survive this change. A mode change never accepts an offer automatically.
  Both expiry and `stop_receiving` emit `receive` with a null folder, `always`
  false and `expired` true only for expiry. Accepted transfers continue.
  A receive command error includes `receiving` true and leaves the old mode intact.
- `send` takes a request `id`, current `peer`, and either `paths` with
  absolute regular-file paths or nonempty `text` with an empty `paths`
  array. An `offer` for inbound content has its own `id`, the target
  `folder`, sender `name`, and any available `files`, `description`,
  `pin` and byte `total`. `answer` takes the offer's `id` and
  boolean `accept`. On accept, `staging` reports the offer `id` and
  32-digit hexadecimal `token` for `.quick-share-<token>.partial` within
  the offer folder. A supervising client may clean up that staging
  directory after the helper process exits.
- `cancel` takes a transfer `id`. `progress` reports `done` and
  `total` in bytes. `end` reports `ok`, `failed`, `cancelled` or
  `rejected` in `outcome`. It may also include final `paths`, accepted
  `text`, or an `error` message. An `error` event without a transfer
  ID reports failures starting discovery or setting up visibility.
- `shutdown` or EOF closes the endpoint and withdraws visibility.
