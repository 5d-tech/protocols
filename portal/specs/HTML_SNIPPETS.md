# HTML snippets — a guide

An agent can return **HTML that a client renders as a bounded, inert display
card** inside the conversation. A snippet is a **view**: it runs no scripts and
has no back-channel. Anything the user wants to communicate — a chess move, a
choice — they type as an ordinary prompt. That single decision (display, not
interaction) is what makes the security story sound: with no scripts there is no
network egress and no way for markup to fabricate a "user" response.

This guide is **not normative**. The rules are in
[Portal.md, "HTML snippets"](Portal.md#html-snippets) and
["Content blocks"](Portal.md#content-blocks); where this guide and the
spec differ, the spec wins. This guide explains the rules and shows how to
follow them.

Two audiences: **agent authors** (§1–§3) and **host implementers** (§4–§5).
Agency is one host: its web app renders snippets, it runs a snippet asset host,
and the `chess` agent of github.com/5d-tech/agents is a worked example.

---

## 1. The `html` content block

An `html` block is an ordinary Portal content block. It appears anywhere
content appears, for example `messageEnd.content` and `artifact.content`.

```ts
interface HtmlBlock {
  type: "html";
  html?: string;   // inline markup — the untrusted document body
  url?: string;    // OR a URL of an immutable asset
  sha256?: string; // lowercase hex SHA-256 of the referenced asset
  title?: string;  // a11y label / card heading
  height?: number; // desired CSS px (a positive integer); the host clamps it
}
```

Exactly one of `html` or `url` is set, and it is not empty. The TypeScript
SDK has two constructors: `htmlBlock(html, opts?)` (inline) and
`htmlRefBlock(url, opts?)` (by reference).

- **Inline (`html`).** The markup rides in the event. This is simple and
  instant, but the event is **durable**: the log replays it in full on every
  hydration. So inline markup is capped at **64 KiB of UTF-8**
  (`MAX_HTML_BLOCK_BYTES`). An agent engine refuses a command with a larger
  block, and a host refuses to render one.
- **By reference (`url`).** The event carries only a small URL, and
  optionally `sha256`. The client fetches the asset and frames it. The asset
  must never change, so that the durable log stays a faithful record of what
  was shown.

The markup is untrusted: an agent (an LLM) wrote it, and for a remote agent an
arbitrary third party did.

---

## 2. Producing snippets (agent side)

A snippet is message content:

```ts
ctx.message().end([
  textBlock('Your move — reply with e.g. "e2e4".'),
  htmlBlock(renderBoard(state), { title: "Board", height: 500 }),
]);
```

The card renders; the user replies by **prompting**. There is no widget, no
elicitation, no callback. A chess game is a sequence of ordinary turns: the
user names a move, and the agent applies it, replies, and renders the board
again. An events-mode agent is a pure function of its durable log, so derive
display state from the log. For example, keep a compact state string in a
durable `ctx.notice(...)` and read it back on the next turn, as the `chess`
example does. Do not trust process memory.

Advertise `htmlSnippets` in the card's `capabilities` as a hint to clients.

---

## 3. Authoring for the snippet runtime

The markup renders inside an opaque-origin frame with **no scripts** and **no
network**. Design for that.

**Available:** inline `<style>`; images and media from `data:` and `blob:`
URLs; inline SVG; fonts from `data:` URLs; ordinary static HTML and CSS
layout.

**Not available (the host enforces this):**

- **Scripts.** The sandbox grants no `allow-scripts`. A `<script>` never
  runs, and inline event handlers never fire.
- **Network.** There are no scripts to send requests, and the content
  security policy denies remote images, fonts, media, styles, and form
  submission. One residual is not closed: a **user-clicked** `<a href>`
  navigates the frame itself. That leaks the click's address, user agent,
  and timing, but no page data. Avoid links in display cards.
- **The parent page.** No access to its cookies, storage, or session; no
  popups, top navigation, downloads, or forms.

**Size:** the inline card is at most **500 × 500** CSS pixels, and content
beyond that scrolls inside the card. Some hosts offer an expanded view that the
user opens from the card; do not depend on it.

**Checklist for agent authors:**

- [ ] One of `html` (at most 64 KiB of UTF-8) or `url` (with `sha256`), never
      both, never empty.
- [ ] Static markup: inline CSS, `data:`/`blob:`/SVG images, no scripts, no
      network, fits in 500 × 500.
- [ ] Display state comes from the durable log, not process memory.
- [ ] The user replies by prompting; do not expect a callback.
- [ ] Prefer `url` for anything large, if your host offers a snippet host.

---

## 4. Rendering a snippet (host side)

The spec's requirements, in the order a renderer meets them:

1. **Check the block.** Exactly one non-empty source, the 64 KiB UTF-8 cap
   on inline markup, a positive integer height, and, when present, a
   64-digit lowercase hex `sha256`. Check this at ingress: a remote agent or
   a hand-written event bypasses every SDK helper.
2. **Isolate it.** Use an empty sandbox (`sandbox=""`): no `allow-scripts`,
   no `allow-same-origin`, no forms, popups, top navigation, or downloads. An
   empty sandbox still renders static HTML and CSS.
3. **Deny the network.** For inline markup, render through `srcdoc` and put
   the policy in a `<meta>` element before the markup:

   ```
   default-src 'none'; connect-src 'none'; img-src data: blob:; media-src data: blob:; font-src data:; style-src 'unsafe-inline'; form-action 'none'; base-uri 'none'
   ```

4. **Frame a `url` only from a trusted snippet host.** Never put an
   arbitrary agent-supplied URL in `src=`; show a placeholder instead. When
   the block has `sha256`, make sure that the bytes you show have that digest
   (see §5 for how a content-addressed host makes this cheap).
5. **Clamp the card** to 500 × 500 CSS pixels. If you offer an expanded view,
   open it only on the user's action, and keep the same sandbox, policy, and
   "generated content" chrome, with a close control that is always visible.
6. **Mark it as untrusted** with chrome that says the content is generated,
   to blunt in-box UI spoofing that isolation cannot address.
7. **Render it inert everywhere,** read-only history included.

A host that cannot meet these requirements does not render the markup at all.
It shows a text fallback, for example the block's `title`.

**Checklist for rendering hosts:**

- [ ] Empty `sandbox` (no `allow-scripts`, no `allow-same-origin`).
- [ ] Policy with `default-src 'none'` and `connect-src 'none'`; no remote
      subresources.
- [ ] `src=` only on a trusted snippet host; `sha256` verified; everything
      else refused with a placeholder.
- [ ] Block validated at ingress (one source, byte cap, height, digest).
- [ ] 500 × 500 clamp; generated-content chrome.

---

## 5. Running a snippet host

The `url` arm points at a snippet host. A dedicated origin keeps the durable
log small, gives the content its own renderer process (site isolation), and
lets the policy travel as a response **header**, which can express `sandbox`
and `frame-ancestors` (a `<meta>` policy cannot).

The spec requires a snippet host that clients frame from to use a dedicated,
cookie-free origin, keep assets immutable for at least as long as the logs
that reference them, serve `text/html; charset=utf-8` with the policy plus
`sandbox` (without `allow-scripts`) and `frame-ancestors`, send
`X-Content-Type-Options: nosniff`, and serve the stored bytes unchanged.

The upload and addressing API is host-specific. **Example (Agency):**

- The key of each asset is the SHA-256 of its bytes. `GET /s/<64 lowercase
  hex>` serves the stored document with long `immutable` caching.
- `PUT /s/<64 lowercase hex>` stores a document. It requires the platform's
  own credential (agent code never uploads), checks that the body's SHA-256
  equals the key (so nobody can poison the store), is idempotent, and caps
  the size.
- The renderer frames only URLs of exactly that form on the configured
  host, with no query or fragment. Because the host verified the hash on
  upload, a URL whose path equals the block's `sha256` already proves the
  digest.
- A remote agent cannot hand out a URL on the platform's host, so its
  snippets stay inline, or the platform re-hosts the markup.

**Checklist for snippet hosts:**

- [ ] Dedicated, cookie-free origin; immutable assets kept at least as long
      as the logs that reference them.
- [ ] `text/html` with the header policy (`sandbox` without scripts,
      `frame-ancestors`, `connect-src 'none'`), `nosniff`.
- [ ] Uploads authenticated and integrity-checked; markup never rewritten.
