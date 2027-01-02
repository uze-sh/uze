## Why

An extension that lists merge requests, tickets or builds cannot open one
(#431). Its actions reach the clipboard and a file inside the checkout, so
authors start a browser from an MCP tool of their own, each with its own idea
of what may be opened and each with a browser that stays behind the other
windows on Windows and WSL. A short reference such as `!1887` cannot be
followed either: a terminal detects only an address written out in full, and
what an extension says is stripped of every escape sequence, as it should be.

## What Changes

- A grant, `open-url:<host>`, in the family and the consent flow of
  `net:<host>`: one exact host, named to the person when they allow the
  extension.
- An action, `open-url "https://<host>/<path with {fields}>"`, run from a
  button, a list row or a key like any other action.
- A property, `href="https://…"`, on `Text`: the declarative spelling of an
  `open-url` on that text. A click and the keyboard open it, and a terminal
  supporting OSC 8 knows it as one of its own links.
- Both take either `https://` written out and what follows it, or exactly one
  reference (`{url}`) that holds a whole address, as an API's answer does.
- One validator for both, run on the finished address: `https`, a granted
  host by its full name, no credentials, no port, a bounded length and nothing
  invisible. What fails is not opened, and the host says why; a `Text` whose
  address fails is drawn as plain text.
- The host says where a link goes before it is opened, and lets the person
  copy the whole address.
- An address is opened only by a click or a key press of the person. The type
  that carries an opening cannot be made from a script's answer, a timer, an
  event or a view being built.
- The opener moves out of `src/ui/worker.rs` into `uze-platform`, one
  implementation each for Linux, macOS, Windows and WSL, where the Windows side
  is tried first. In a remote session no opener is started: the address is
  shown, to copy.
- As a last, separate step that may land later: the way to open a page on
  Windows and WSL is chosen by measuring which brings the browser to the front.
- **BREAKING** for a manifest that spells one: `net:<host>` takes a name that is
  a number in every label only as an IPv4 address of four decimal parts. Another
  spelling of the same address (`net:127.1`) is refused by the check, so the
  word a person allows is the host that is reached. Every other host stands.
- `extension check` and the editor refuse an `open-url` or an `href` with no
  grant for it, and one whose written host is not granted.
- The showcase gains an extension with both, and the component catalog a
  section and a recording.

Not in this change: any scheme but `https`, a host named by an IP address,
`localhost` or a single label, opening a local path (that is
`open-path`), a list of hosts kept by the operator in `config.toml`, MCP,
links inside `Markdown`, `fetch` moving to this validator, and links outside
the body of a view, a drawer or an overlay (a header's is a known follow-up).

## Capabilities

### New Capabilities

- `extension-links`: what an extension may open in the person's browser, who
  decides it, how a link is drawn, pressed and named, and how the address
  reaches the browser.

### Modified Capabilities

- `extension-views`: "Nothing an extension supplies reaches the terminal
  unsanitized" now also says who writes a hyperlink sequence and out of what.
- `extension-scripts`: how a `net:` grant spells a host that is an address.

## Impact

- `crates/uze-contract`: the grant, the action, `href` in the catalog, and the
  address type with its validator. It gains a direct dependency on `url`,
  which the shipped binary already contains through `uze-core`
  (`deno_task_shell` → `deno_path_util`), so nothing is added to the lock.
- `crates/uze-core/src/capability/extension/`: reading and refusing both.
- `crates/uze-extensions`: the gesture a command and a hit carry, the opening
  an action resolves to, and the link a `Text` is bound to.
- `crates/uze-application`: the hosts that stand accepted for an extension
  where it is, and the words of the grant.
- `crates/uze-platform`: the opener, and whether the session is a remote one.
- `src/ui/`: the link's drawing, its targets, the sequence written after every
  other pass over a frame, and the toast.
- `src/cli/lsp/`: completion, hover and diagnostics.
- `extensions/links`, `docs/extensions/`, the author Skill,
  `web/content/docs/workspace/extensions.mdx`, the design-system skill,
  `docs/architecture/invariants.md` and `system-context.mmd`.
- A journey, and a stand-in browser `uze-testkit` writes into the journeys'
  world.
- No new dependency of any kind, dev-dependencies included.
- No persisted record changes shape: a grant is kept as the word a manifest
  spells it with.
- It is implemented after `extension-view-keyboard` lands, whose ring of
  controls is a link's way from the keyboard.
