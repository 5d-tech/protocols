# PIC sign-in

**Draft for implementers.** This extension defines how a client gets access to
[Personal Intelligence and Context](README.md) starting with a provider URL.
The direct bearer path below is already part of axe v1. The discovery, pairing,
session and direct OAuth interfaces are proposed. They do not change an existing
launch or advance the [PIC compatibility date](agent-process.md#runtime-version).

The keywords MUST, MUST NOT, SHOULD and MAY have their [axe meanings](README.md).
Requirements for the extension apply only to implementations of this draft.

## Choose a path

| What the client has | First request | Credential for service calls |
| --- | --- | --- |
| A run token and service URLs from a trusted host | Call the supplied service directly | Run bearer |
| An HTTPS provider URL | Read provider information, then discover the sessions resource for OAuth | Run bearer |
| An explicitly chosen HTTP loopback provider | Read provider information, then pair on this device | Run bearer |
| An HTTPS MCP URL in an external MCP client | Follow the MCP authorization challenge for that URL | OAuth access token for that MCP URL |

A provider MAY serve only pre-provisioned runs. A provider offering sign-in
MUST support the flow for its advertised transport. It MAY offer inference,
runtime tools or both. A provider offering runtime tools MUST expose them as
MCP. An HTTPS provider offering sign-in and tools MUST support direct MCP
authorization at the same endpoint. No central registry, agent index, Portal
server or particular operator is required.

The person chooses the provider. Show the actual host and, when different,
the issuer before authorization. Explain where inference runs and which app
will receive tool results. A client MUST NOT switch provider, scan the local
network, downgrade HTTPS or start another sign-in method after failure
without a new choice.

## Direct bearer access

A host can provision a sandbox, native app or other trusted client with
an existing run. **The provider MUST accept the run bearer directly at each
service authorized for that run.** The provider MUST NOT require OAuth,
registration, pairing, a browser, a cookie or a call to the sessions
service first. The client MUST treat the token as opaque. A provider can
support this path entirely offline.

For example, the host can supply these [launch settings](agent-process.md#environment).
All tokens and identifiers in examples are illustrative.

```text
PIC_VERSION=2026-12-11
PIC_URL=https://provider.example/pic
PIC_TOKENS_URL=https://provider.example/pic/tokens
PIC_AUTH_TOKEN=example-run-token
```

A client can make either request first, independently of the other.

```http
GET /pic/tokens/models HTTP/1.1
Host: provider.example
Authorization: Bearer example-run-token
```

```http
POST /pic/mcp HTTP/1.1
Host: provider.example
Authorization: Bearer example-run-token
Content-Type: application/json
Accept: application/json, text/event-stream
MCP-Protocol-Version: 2026-07-28
Mcp-Method: server/discover

{"jsonrpc":"2.0","id":"d1","method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}}}
```

- Send exactly one `Authorization: Bearer <token>` header on every protected
  request, including MCP discovery. The [broker](ModelBroker.md#base-url-and-authentication)
  and [RT](RuntimeMCP.md#transport-and-authentication) retain their own wire formats.
  `server/discover` describes MCP after authentication. OAuth resource
  discovery happens without credentials.
- Use the supplied roots exactly. Remove one trailing slash before appending
  a route. Never derive another service from a provisioned root. The
  [existing aliases](agent-process.md#compatibility-with-existing-agents),
  including `AGRT_AUTH_TOKEN`, and [secret substitution](agent-process.md#secrets)
  still apply. A guest echoes a placeholder unchanged. Only the trusted host
  may replace it, and only for the configured destinations.
- The provider authenticates the run on each request and checks its current
  permissions. A run bearer can ask for a [requestable grant](RuntimeMCP.md#requestable-grants).
  It cannot approve that request, expand its own permissions, open or renew
  a run or sign a person into an app.
- On `401` stop using that credential and report the failure to its supplier.
  Never submit it to a discovered URL or exchange it for an OAuth token.
  Even if the challenge advertises OAuth, a client using a supplied bearer
  MUST NOT initiate an interactive login on its own.
- A host owns provisioning, renewal, revocation and secure delivery to the
  process. The process gets only its run credential. Keep OAuth access and
  refresh tokens, pairing secrets and upstream credentials outside the
  sandbox. A client MUST NOT follow redirects on bearer requests, even
  within the same origin.

## Provider URLs

The following rules apply when starting from a provider address. They MUST
NOT rewrite existing service settings or saved profiles.

1. Use HTTPS when the scheme is omitted. For an explicitly selected loopback
   address the client MAY offer HTTP, showing the full origin before pairing.
   HTTP is permitted here only for literal `localhost`, `127.0.0.1` or `[::1]`.
   Reject alternate numeric spellings before URL normalization. A connection
   to `localhost` MUST terminate on loopback.
2. Require an absolute URL with a host and no user information, query or
   fragment. Reject ambiguous path separators, dot segments and encoded
   forms of them. Use the serialized origin, including a non-default port.
3. A bare origin or `/` selects `/pic`. Otherwise keep the explicit path,
   removing a final slash. Append the suffix to the full base. For example,
   `https://p.example/team/pic/` selects `https://p.example/team/pic/mcp`
   for RT. A pasted MCP endpoint is already complete.

| Suffix | Purpose | Authentication |
| --- | --- | --- |
| `/info` | Discover authentication methods, services and model types | Public |
| `/sessions` | Open, renew or close a run | OAuth for this resource, or a local pairing code to open |
| `/tokens` | Model broker base | Run bearer with inference access |
| `/mcp` | Runtime MCP | Run bearer with RT access or OAuth for this MCP resource |
| `/approvals/{id}` | Optional owner review UI | Provider's owner authentication |
| `/pair` | HTTP loopback pairing | Local consent and proof of possession |

Keep old routes working at their old addresses during migration. Do not
redirect a bearer request. For example, an existing profile with roots
`/rt` and `/tokens` still calls `/rt/mcp` and `/tokens/models`. A new profile
for a bare origin uses `/pic` and `/pic/tokens`. A saved profile MUST retain
its previous interpretation until explicitly migrated.

## Provider information

An app starting from a provider URL first sends `GET <base>/info`. A provider
offering sign-in MUST serve this document without authentication. A host
that supplies only provisioned runs MAY omit it. A client with provisioned
credentials or a direct MCP URL skips this step.

For example, a provider serving both services could return this response
to `GET /pic/info`.

```json
{
  "pic_version": "2026-12-11",
  "authentication": ["oauth", "bearer"],
  "services": {
    "models:inference": { "model_types": ["llm", "systemone", "image", "speech"] },
    "runtime:tools": { "tool_names": ["memory_search", "web_search", "web_fetch"] }
  }
}
```

A local provider with one text model can support offline pairing.

```json
{
  "pic_version": "2026-12-11",
  "authentication": ["pairing", "bearer"],
  "services": {
    "models:inference": { "model_types": ["llm"] }
  }
}
```

The client MUST omit credentials and cookies and MUST reject redirects.
The provider returns `200` with `Content-Type: application/json`.
All three fields are required.
The response MUST be public and independent of the caller. Omit accounts,
installed model identifiers, voices, connector names, grants and secrets.

- `pic_version` is the [PIC compatibility date](agent-process.md#runtime-version).
- `authentication` is a nonempty array of distinct method names. `oauth`
  starts [HTTPS discovery](#https-discovery-and-authorization). `pairing`
  starts [local pairing](#local-pairing) on explicitly selected HTTP
  loopback. `bearer` describes direct use of an existing run token.
  It never asks the person to paste a token into a new provider.
- `services` is an object keyed by the service scopes offered at this base.
  List at least one service. Omit unsupported services.
- `models:inference` MUST contain a nonempty `model_types` array of distinct
  [model alias types](ModelBroker.md#model-aliases). List only types this
  provider can serve. A client MUST NOT assume `llm` when the list is missing.
- `runtime:tools` MUST contain a `tool_names` array. List every tool the
  provider offers at this base independently of any account, including tools
  that may require approval. Each entry MUST be a distinct, nonempty
  string. Use [RT tool names](RuntimeMCP.md#tool-names-in-a-client) exactly
  as they appear in `tools/list`, without a client prefix. Names are
  case-sensitive. Never include tools discovered from a person's
  connected accounts or a particular run. An empty array means the provider
  offers RT but has no provider-wide tools to advertise.

Ignore unknown fields, methods, services and model types. Never interpret an
unknown name as a supported one. The client MUST stop before registration or
pairing if the document is invalid, the transport has no compatible sign-in
method or a required service, model type or provider-wide tool is absent.
An optional model can remain unavailable. Check account-specific tools
only after authentication. A document cannot change the selected base,
designate an issuer, relax transport rules or authorize a fallback after
a failure.

Use this information to check compatibility before asking for consent.
OAuth resource metadata still determines which scopes the app can request.
The grant and the [open response](#open-and-manage-a-run) determine access.
After opening, use [`GET /models`](ModelBroker.md#get-models) for the run's
aliases and availability. Advertising a type gives no guarantee that a
particular model or feature is available to a run.

The public tool list grants no access. After authentication, use
[RT information](RuntimeMCP.md#pic-information) and
[`tools/list`](RuntimeMCP.md#identity-scoped-registration) for the current
run. The run can omit advertised tools and include private tools. Only
use the authenticated listing for tool definitions and registration with
a model. A listed tool can still require owner approval.

## HTTPS discovery and authorization

### Discover the resource

After checking provider information, an app uses the exact sessions URL.
A direct MCP client starts with the exact MCP URL. These are distinct
OAuth resources, even on the same provider. Each supported resource MUST
publish public [RFC 9728](https://www.rfc-editor.org/rfc/rfc9728.html) metadata. Insert
`/.well-known/oauth-protected-resource` between the origin and the entire
resource path, including any tenant prefix. For example, a client can fetch
the following document without first calling a tool.

```http
GET /.well-known/oauth-protected-resource/pic/sessions HTTP/1.1
Host: provider.example
```

```json
{
  "resource": "https://provider.example/pic/sessions",
  "authorization_servers": ["https://login.example"],
  "scopes_supported": ["models:inference", "runtime:tools"]
}
```

For either resource, a missing bearer MUST yield `401` with the corresponding
metadata URL. For example, the MCP challenge is

```http
HTTP/1.1 401 Unauthorized
WWW-Authenticate: Bearer resource_metadata="https://provider.example/.well-known/oauth-protected-resource/pic/mcp", scope="runtime:tools"
```

The MCP document names `https://provider.example/pic/mcp` as its resource
and lists `runtime:tools`. On an MCP endpoint offering sign-in, this challenge
replaces the RT challenge for a missing credential. For an invalid credential,
keep the RT `error="invalid_token"` and `error_description` parameters and add
`resource_metadata` and `scope`. Preserve the RT error body in both cases.
A provider serving only provisioned runs keeps the existing RT challenge.

Clients MUST require an exact `resource` match and a nonempty issuer list.
Use the first issuer and the [Portal issuer lookup order](../../portal/specs/Portal.md#signing-in).
Require an exact `issuer` match and HTTPS endpoints from that metadata.
The issuer MUST advertise OAuth authorization, token and registration
endpoints, `S256` in `code_challenge_methods_supported` and
`authorization_response_iss_parameter_supported: true`.
Reject a challenge pointing away from the resource's metadata URL.

### Register a client

PIC issuers MUST offer open dynamic registration for each resource they serve.
A sessions client uses it on first use. For direct MCP, follow
[MCP client registration](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization/client-registration).
An issuer for direct MCP MUST also support HTTPS Client ID Metadata
Documents and advertise `client_id_metadata_document_supported: true`.
Keep dynamic registration available for clients that need it.

When loading a Client ID Metadata Document, the issuer MUST apply the
[MCP security requirements](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization/security-considerations).
Require a public HTTPS URL with a path, an exact match between the URL
and the returned `client_id`, and an exact registered callback subject to
the native port exception below. Block private and local destinations at
connection time, redirects and oversized responses. Fetch without cookies
or credentials. A failed check MUST stop this attempt.

1. For dynamic registration, post to the issuer's advertised
   `registration_endpoint` using [RFC 7591](https://www.rfc-editor.org/rfc/rfc7591.html).
   A PIC issuer MUST support registration without a preassigned ID, developer
   account or initial access token. Browser apps MUST NOT rely on a
   client secret. Fail clearly if registration is unavailable.
   Here is a public client registration request.

   ```json
   {
     "client_name": "Editor",
     "redirect_uris": ["https://editor.example/callback"],
     "grant_types": ["authorization_code"],
     "response_types": ["code"],
     "token_endpoint_auth_method": "none"
   }
   ```

   The issuer returns `201` with registered metadata and a new `client_id`.
   Reuse it only for the same app, provider, issuer and registered callbacks.
   Public clients use `token_endpoint_auth_method: "none"`.
   Validate every redirect URI.
   Require exact matching, subject only to the native loopback port rule in
   [RFC 8252](https://www.rfc-editor.org/rfc/rfc8252.html#section-7.3).
   Rate-limit registration. Do not fetch arbitrary URLs from submitted metadata.
2. A provider MAY verify a publisher ahead of time by checking control of
   the app domain and binding the publisher to the app and exact redirect
   URIs. Display verification only while the binding is current and matches.
   Otherwise display the destination and mark the app unverified. Apply the
   same rules to every registration method.

### Obtain consent

1. A public client ID, app name, publisher badge, metadata document or PKCE
   verifier alone cannot authenticate the calling app. For a new authorization
   request, the issuer MUST obtain fresh owner consent unless it independently
   verifies the app and the existing consent still covers the request.
   Examples include authenticated confidential clients and platform-verified
   app links. A native loopback callback alone is insufficient
   ([RFC 8252 §8.6](https://www.rfc-editor.org/rfc/rfc8252.html#section-8.6)).
   A new authorization without that proof MUST receive a separate grant.
   Never inherit another installation's runs, approvals or spending authority
   by matching a client ID. Refresh within an existing grant remains possible.
2. Use authorization code with [PKCE S256](https://www.rfc-editor.org/rfc/rfc7636.html).
   Bind a fresh one-time `state`, verifier, redirect URI, client, provider,
   issuer and resource to the initiating browser session or native app
   instance. Reject a callback from another session or instance. Require
   the issuer to advertise and return [RFC 9207](https://www.rfc-editor.org/rfc/rfc9207.html) `iss`.
   Verify `state` and `iss` before exchange. Reject a late callback after a
   provider switch. Redeem the code once at the selected issuer with the
   verifier and same redirect URI.
3. Send the exact [resource](https://www.rfc-editor.org/rfc/rfc8707.html)
   on authorization, exchange and refresh. Issue access tokens for one
   resource only. A refresh MUST preserve the resource, client and owner
   and MUST NOT widen scope. Protect refresh tokens against replay per
   [RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html). Require separate
   consent for unattended work.
4. Record consent by owner, client, issuer, resource and grant. Show the
   exact service, data, tools and potential costs. Request `models:inference` for broker
   access and `runtime:tools` for RT. The sessions resource may grant either
   or both. Direct MCP permits only `runtime:tools`. Neither scope alone
   grants a specific tool, connector, memory access or payment. Ask again
   for broader scopes. Declining an increase preserves earlier grants.
   Tokens for a hosted Portal root or an agent registry have no PIC authority.
   Apply the [owner decision](#owner-decisions) and [spending](#spending-authority)
   requirements even when one screen presents both choices.

An app that needs account identity additionally requests `openid` from an
issuer supporting [OpenID Connect](https://openid.net/specs/openid-connect-core-1_0.html).
Use a fresh nonce and validate the ID token's signature, issuer, audience,
expiry and nonce. Identify the account by `(iss, sub)`. For identity alone,
stop there. An access token, email address, local pairing or `session.userId`
is insufficient proof of identity. An OAuth-only provider can supply PIC
services without signing the person into an app.

## Open and manage a run

Use `POST <base>/sessions` with JSON. The HTTPS client sends its sessions
access token in `Authorization: Bearer <access-token>`. An app needs no
bundle, sandbox or hosted chat. A direct MCP client skips this entire step.

```json
{
  "op": "open",
  "scope": "models:inference runtime:tools",
  "runtime": { "model": { "default": { "type": "llm" } }, "web": ["search"] }
}
```

- `scope` is a nonempty, space-separated set of the requested PIC service
  scopes. Reject any service outside the intersection of the current
  grant and the presented access token's scopes. Never silently substitute
  an unrequested service.
- Optional `runtime` uses the [manifest runtime fields](file-format.md)
  to request model aliases and capabilities. Omitted capability lists
  request nothing. With inference and no model block, request one `default`
  text alias. Reject model requests without inference and tool requests
  without RT. The provider MUST enforce the approved selection, including
  the bounds on permissions that can be requested later. Unsupported
  required models or connectors fail the open.
- Validate the owner, app, resource, current grant and selected services
  before issuing a fresh run. Bind these to the provider's record. A caller
  cannot supply an owner, a grant or another app's run to inherit access.

Return `201 Created` and a JSON object, for example

```json
{
  "session_id": "s_1",
  "run_token": "example-run-token",
  "expires_in": 3600,
  "pic_version": "2026-12-11",
  "tokens_url": "https://provider.example/pic/tokens",
  "runtime_url": "https://provider.example/pic"
}
```

`session_id` is an opaque nonempty string. It identifies the run and grants
no authority. `run_token` is a fresh opaque bearer for this run. `expires_in`
is a positive integer lifetime in seconds from issuance. `pic_version` is the
[PIC compatibility date](agent-process.md#runtime-version), independent of
the MCP revision. All four fields are required.

Return `tokens_url` exactly when inference was granted and `runtime_url`
exactly when RT was granted. They are absolute service roots. For sessions
opened by this draft they MUST equal the selected base plus `/tokens` and
the selected base, respectively. Reject a missing, extra or mismatched
service before sending the token. Use these fields as `PIC_TOKENS_URL` and
`PIC_URL` with `run_token` as `PIC_AUTH_TOKEN`. A trusted host may instead
expose those services through a credential-substituting proxy. A tools-only
app does not need a broker. An axe launch still has to satisfy the
[process environment](agent-process.md#environment).

For a model-only run, the following is a complete open request.

```json
{ "op": "open", "scope": "models:inference" }
```

The response omits `runtime_url`. Read [`GET /models`](ModelBroker.md#get-models)
for session aliases before use. Do not assume capabilities that the broker has
not advertised. With RT, use [PIC information](RuntimeMCP.md#pic-information)
and list current tools. An app cannot gain a service by guessing its URL.

### Run bearer limits

For each open, redemption or renewal, the provider MUST generate a new
run token with at least 128 bits of entropy from a cryptographically secure
random generator. Apply the same minimum to pairing codes and private
poll handles. See [RFC 6749 §10.10](https://www.rfc-editor.org/rfc/rfc6749.html#section-10.10).
The six-digit display value has no authority.

Every run token issued through this extension MUST have a finite expiry
and be individually revocable. Its lifetime SHOULD be at most one hour
([RFC 6750 §5.3](https://www.rfc-editor.org/rfc/rfc6750.html#section-5.3)).
Bind it to the provider, owner, app, grant, run and authorized services.
Check those bindings, expiry, revocation and the service permission at
each request and before dispatch. A run token grants no access to another
tenant at the same origin. Closing one run MUST invalidate its tokens
without revoking sibling runs. Host-provisioned runs retain their existing
launch contract.

### Renewal and revocation

- For an HTTPS run, post `{"op":"renew","session_id":"s_1"}` with a current
  sessions access token for the same owner, app and grant before expiry.
  Check authorization again. On success return `200` with the same response
  shape and session ID. Require authority for every retained service.
  Rotate the run token atomically and invalidate the old token. Renewal
  MUST NOT add services, widen permissions or extend the original
  deadline of a temporary permission or approval. A lost
  renewal response requires recovery by the host, never a retry of billable work.
- Post `{"op":"close","session_id":"s_1"}` with the same authorization to
  close the run. Return `204` on success, including a repeated close by
  the same authorized caller. Closing a run leaves the app grant intact.
  A local owner can close a paired run through the private provider UI.
  Pair again for a new local run. A pre-provisioned run uses its host's
  lifecycle and needs neither HTTP operation.
- The provider MUST let the owner revoke each resource grant independently.
  An issuer that issues refresh tokens MUST advertise a `revocation_endpoint`
  and support [RFC 7009](https://www.rfc-editor.org/rfc/rfc7009.html) for them.
  Discard local credentials when disconnecting.
  On grant revocation, refuse refresh, new work, scheduled starts and pending
  approvals under that grant, including on already issued run credentials.
  Recheck on each request and before dispatch or approval redemption.
  Closed, expired and revoked runs cannot be renewed. Unrelated grants
  remain usable. Never silently replay a call with an unknown outcome.
  Ordinary OAuth access token expiry requires a fresh access token for
  further OAuth requests. A run bearer has its own expiry. It MUST NOT
  remain usable beyond the lifetime of the underlying grant.

For PIC session and pairing messages, use `Content-Type: application/json`
for bodies and `Cache-Control: no-store` on responses. Return errors as
`{"error":"<code>"}`. Use `400 invalid_request` for malformed requests,
`400 invalid_grant` for invalid or spent codes, `401 invalid_token` for
invalid credentials, `403 insufficient_scope` for a disallowed service,
`403 access_denied` for a refusal and `404 session_unavailable` for a
missing, expired or inaccessible run. Use `429` with `Retry-After` for rate
limits. OAuth, RT and broker routes retain their own error contracts.

## Local pairing

HTTP loopback pairing is a PIC exchange. [RFC 9728](https://www.rfc-editor.org/rfc/rfc9728.html#section-2)
requires HTTPS for a protected resource. The native OAuth callback exception
does not extend to an HTTP issuer. A private HTTPS server follows the HTTPS
flow. A trusted host that already supplied a run bearer needs no pairing.

### Local trust and lifetime

Plain HTTP identifies a loopback address. It cannot authenticate the
process listening there. PKCE protects code redemption only. Clients MUST
use plain HTTP only on a trusted device where the person trusts the local
processes that could bind that address. Show that assumption before pairing.

- For plain HTTP, the client MUST keep secrets in memory for one live
  pairing and run. The provider MUST bind pending requests, codes and runs
  to its current instance and invalidate them on restart. On client exit,
  reload, a known listener change, loss of trust or expiry, discard those
  secrets. The client MUST pair again with owner confirmation before
  further use. A saved address or client ID never restores access.
- If the client needs to keep credentials across restarts, or cannot trust
  other local processes, it MUST use an authenticated channel. Examples
  include locally trusted HTTPS or a host-managed private channel that
  verifies the peer using the operating system. Bind stored credentials
  to the verified provider identity and service root in protected storage.
  Verify the peer before sending any secret on each new connection.
  If identity changes or verification fails, withhold credentials.
  Require a new trust decision and fresh authorization. Never fall back
  to plain HTTP.

Both options can work offline. This rule leaves a trusted host free to
supply a run directly over its own private transport.

### Pair on this device

1. Bind the listener only to loopback. Check the connection, `Host` including
   port and any browser `Origin`. Keep every exchange and service on the
   chosen origin. The owner opens a trusted local UI independently. No
   internet connection, public registration, hosted relay or account is needed.
2. Generate a new PKCE verifier and its S256 challenge. POST the following
   JSON to `<base>/pair`. The `request` is the open request above.

   ```json
   {
     "op": "start",
     "client_name": "Editor",
     "code_challenge_method": "S256",
     "code_challenge": "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM",
     "request": { "op": "open", "scope": "models:inference" }
   }
   ```

   Register locally on first use. A returning client MAY include a prior
   `client_id` for this provider. Never take it as proof of identity or
   consent. Return `201`, for example

   ```json
   {
     "client_id": "c_local",
     "request_id": "example-private-poll-handle",
     "confirmation": "028451",
     "expires_in": 180,
     "interval": 3
   }
   ```

   The provider generates an unguessable private request ID (at least
   128 random bits) and a six-digit confirmation string for display on
   both screens. Neither the display value nor the app name is a secret.
   Show the actual browser origin or local app, requested access and
   inference destination. Require an explicit matching decision in the
   private owner UI under the [owner decision rules](#owner-decisions). The public
   pairing endpoint MUST NOT accept a decision.
   Treat poll handles, codes and verifiers as secrets. Keep them out of URLs.
   A caller-supplied name cannot verify a native app. Mark it unverified
   unless the host can establish its identity independently.
3. POST `{"op":"poll","client_id":"c_local","request_id":"example-private-poll-handle"}`
   to the same pairing URL, waiting at least `interval` seconds between polls.
   Bind the request to the client, browser origin (including its absence),
   provider, challenge and stored open request. Return `202` with
   `{"status":"pending"}`, `403 access_denied` on denial, or `200` with
   `{"code":"example-single-use-code","expires_in":30}` on approval. Times
   are positive integer seconds. Expired or cancelled requests fail with
   `400 invalid_grant`. A client can cancel a pending request with the
   same fields and `op: "cancel"` (`204`).
4. POST to `<base>/sessions` on that origin without an OAuth token.

   ```json
   {
     "op": "redeem",
     "client_id": "c_local",
     "code": "example-single-use-code",
     "code_verifier": "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
   }
   ```

   Verify all bindings and S256 before atomically consuming the short-lived
   random code and opening one run from the approved request. Recheck
   that the decision and grant are still valid. Redemption MUST NOT
   override scopes or other stored choices. Repeated polls
   MUST NOT mint additional codes. Reject a changed origin, verifier, client,
   expired code or replay. Return the same `201` run response. Rate-limit
   starts, polls and redemption. Pairing confers no hosted account identity.

## One MCP endpoint

A provider supporting both caller types MUST use one MCP URL for RT. For an HTTPS
provider with sign-in, follow [MCP authorization](https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization)
and the resource discovery rules above. The MCP client needs only that URL.
It never handles an internal run credential or calls `/sessions`.

Both kinds of credential travel as [bearer tokens](https://www.rfc-editor.org/rfc/rfc6750.html).
The header scheme alone cannot distinguish them.

1. Reject duplicate credentials. Select one validation path using disjoint
   token formats or authoritative provider records. An unverified claim,
   client name, transport header, cookie or caller-supplied session ID
   cannot grant access. Reject unknown, ambiguous, expired or revoked
   credentials with `401`. **Never try another validator after failure.**
2. A run bearer selects only its existing run. Enforce the
   [stateless RT profile](RuntimeMCP.md#mcp-base), including its envelope
   and matching headers, even on a server that also accepts older clients.
3. For OAuth, validate the issuing authority, exact MCP audience, expiry,
   client, owner, `runtime:tools` scope and active grant. Bind a separate
   runtime context to this owner, client, resource and grant. Keep it
   isolated from other grants and agent runs. Do not create a hosted chat
   or grant inference implicitly. A sessions access token cannot call MCP.
   An MCP access token cannot open a session or call the broker.
4. Support the current stateless transport and, for direct OAuth clients,
   [Streamable HTTP 2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)
   starting with `initialize`. Bind negotiated state to the authenticated
   context. Authenticate every request. A missing version header alone
   MUST NOT select a different protocol revision. Never interpret a
   transport session ID as authentication.
5. Use the same registration, filtering, metering and approval checks for
   both paths. Show only tools and resources the app can use or request
   within its grant. A valid credential lacking the service scope gets
   `403`. Keep individual capability refusals in the applicable MCP format.

Use [RT approvals](RuntimeMCP.md#url-elicitation) for stateless calls.
For earlier revisions use only interactions defined by the negotiated
revision, such as [URL elicitation](https://modelcontextprotocol.io/specification/2025-11-25/client/elicitation).
When no supported review path exists, offer only preapproved operations and
refuse any call needing a new decision. Preserve existing host cards and
state-only waits. A provider MUST authenticate the owner and check the
stored app, run, grant and request before displaying details or accepting
a decision. A call approval cannot expand OAuth scope or authorize other runs.
Verify the link's origin against the provider before offering it. Opening
a link or sending `accept` does not approve anything. If automatic retries
end while waiting, retain the opaque `requestState` and resume the same
call with a fresh request ID after the decision.

A local stdio adapter MAY pair on the device and translate the downstream
client's MCP revision to stateless RT. Keep the bearer on the device and
use a separate pairing or provisioned run per client. The adapter MUST
preserve approval boundaries and disclose when results go to a remote app.

### Direct MCP runtime lifetime

For direct OAuth calls, a runtime context counts as one run for
[RT grant durations](RuntimeMCP.md#requestable-grants). The provider MUST
create it atomically on the first authorized MCP request. Bind it
to the issuer, owner, client, exact resource and individual grant. Isolate
each negotiated transport session when one exists. For stateless requests,
keep at most one current context per grant. Concurrent conversations using
that grant share run permissions. The provider MUST show the owner the
app, this scope and the end time when offering a run permission. For a
shared context the provider MUST offer a single-call choice by default.
An app that needs independent stateless contexts MUST obtain separate
grants. A conversation ID supplied by a client cannot establish isolation.

- The provider MUST set a finite absolute deadline at creation and let
  the owner end the context. The context ends at the
  earliest of that deadline, owner closure, grant expiry or revocation,
  or termination of its bound transport session. A dropped HTTP connection
  alone does not identify a run boundary.
- Activity, reconnects, token rotation and OAuth refresh MUST NOT move
  the deadline or extend temporary permissions. A fresh context gets a
  new identity. Never revive a closed context. Discard its pending and
  unspent approvals and all run permissions. Refuse stale retries even
  if a new context now exists.
- A still-authorized new request MAY start another context. Only a separate,
  explicit owner grant for future runs within the same app and resource
  grant may persist. An individual call approval can never carry over.

## Owner decisions

Apply these rules to sign-in consent, pairing, runtime approvals and
spending decisions. They cover both MCP revisions, host cards and the
private owner UI. A local provider MAY rely on a trusted operating system
session for owner authentication.

1. The provider MUST authenticate the owner and check ownership before
   displaying a request or accepting a decision. Neither a URL nor access
   to loopback proves ownership. Browser decision pages MUST prevent framing
   (for example, `Content-Security-Policy: frame-ancestors 'none'`).
   A browser decision MUST require an explicit action via POST with
   server-validated CSRF protection bound to the owner session. A GET,
   page load or MCP response MUST NOT record a decision. See [RFC 9700 §4.16](https://www.rfc-editor.org/rfc/rfc9700.html#section-4.16).
2. The provider MUST store an immutable request with the owner, app,
   resource, applicable grant and run, requested access, duration choices,
   cost bound and finite decision deadline. Show the requesting app,
   verification status, destination, affected data, action, duration and
   any maximum charge with its units. Render untrusted labels and arguments
   as data. Accept only offered choices.
3. The provider MUST atomically accept only the first valid decision while
   pending. An expired, denied, cancelled or revoked request cannot be
   approved. Give approved requests a finite redemption deadline. Bind
   both deadlines to any earlier run or grant expiry. Recheck the bindings
   and current authority at redemption and immediately before dispatch.
4. For a runtime call, the provider MUST apply the [RT approval rules](RuntimeMCP.md#approvals-mrtr)
   across all transports. Bind the stored operation to its target, definition
   and canonical arguments. Atomically claim an approval once and execute
   only the stored operation, at most once. A changed definition invalidates
   it. Retry arguments cannot alter it. A grant of longer duration requires
   an explicit owner choice and remains subject to the approved scope.

## Spending authority

These requirements apply only when an operation can incur a charge or
consume a paid allocation. Free providers need no billing system.

- The provider MUST obtain explicit owner authorization for the app,
  resource, permitted services, funding source, limit, units and period.
  Show them before consent and bind the decision to the current grant.
  A tool permission or OAuth scope alone MUST NOT authorize spending.
  Do not switch to another funding source without authorization.
- Before dispatch, the provider MUST bound the maximum cost of each
  operation, including streamed output and billable tools. It MUST
  atomically reserve that amount against all applicable limits,
  including the account and app limits. Enforce the limits
  across concurrent runs and both MCP credential types. If authority,
  available funds or a reliable bound cannot be established, refuse the
  billable operation. Stop before exceeding the reservation.
- Bind the reservation to a stable provider operation ID. Keep that ID
  across retries even if the JSON-RPC ID changes. Recheck authority before
  dispatch. The provider MUST settle actual usage once and release the
  unused amount. After an unknown outcome, retain the reservation and
  reconcile before releasing funds or repeating work. Retries MUST NOT
  cause a second charge. Revocation blocks new work and leaves the provider
  responsible for settling work already dispatched.

## Browser and network boundaries

- Run private and local discovery on the person's device. Require explicit
  selection before requesting local network access. If blocked, offer a
  local UI or native client. Never divert prompts or credentials to a relay.
- Support browser preflight on discovery, registration, exchange and service
  routes. Allow the required methods and headers, including `Authorization`,
  `Content-Type` and MCP headers. Expose `WWW-Authenticate` to the client.
  Validate the exact registered or paired origin on protected browser calls.
  Reject an invalid origin with `403`. Never rely on CORS as authentication.
  Do not enable cross-origin reads of the private owner UI.
- Treat every discovered endpoint as untrusted. Hosted clients MUST block
  local and private network destinations at connection time, including
  after DNS resolution. Reject redirects for discovery and back-channel
  requests. Browser navigation for authorization is a separate operation.
  Apply URL and transport checks to each endpoint before sending any secret.
- Keep credentials and pending attempts separate by provider, issuer,
  client, account and resource. Never put bearer credentials in a URL, tool
  argument, prompt, log or trace. Use HTTPS except for explicitly selected
  loopback services and host-controlled private transports. Changing provider
  requires a new authorization for that provider.

## Conformance

[Sign-in vectors](pic-sign-in-vectors.json) separate the existing run
contract from the proposed extension. In `addresses`, `afterInfo` is the next
request after a compatible provider response. In `providerInfo`, `requires`
lists the model types and service scopes the app needs. `requiresTools`,
when present, lists required provider-wide tool names. `stop` means the
client makes no further request. Exercise each supported path and check
refusals before dispatch. Also run the
[RT transport](runtime-transport-vectors.json) and
[approval](approval-result-vectors.json) vectors. For a local-only model,
repeat pairing, inference and revocation with external networking disabled.
Check the random generator and entropy at issuance by inspection. An
example token or a sample of distinct values cannot establish entropy.
