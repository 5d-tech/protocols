<!-- The model broker: the OpenAI-compatible inference endpoint a host serves to an agent at PIC_TOKENS_URL (chat, SystemOne, images and speech), and how a request's `model` resolves against the aliases a launch pinned. -->

# The model broker

The model broker is the part of PIC (Personal Intelligence and Context, see
[README.md](README.md)) that serves inference to an agent. It is an
OpenAI-compatible HTTP API at the base URL in the agent's `PIC_TOKENS_URL`
environment variable. It serves only the models that the launch pinned to the
agent's model aliases, and it is authorized by the same per-run credential as RT
([RuntimeMCP.md](RuntimeMCP.md)): its token interface is part of RT's definition.

The keywords **MUST**, **MUST NOT**, **SHOULD**, **SHOULD NOT**, and **MAY** have
their RFC 2119 meanings. "Client" means any program in the sandbox that calls the
broker: the agent process, a harness, or a tool it runs.

## Base URL and authentication

See [direct bearer access](PICSignIn.md#direct-bearer-access) for an example.
The broker takes a run credential even when the host obtained that credential
through OAuth. An OAuth access token for the sessions service or MCP has no
authority at the broker.

- Every route is relative to `PIC_TOKENS_URL`. A client MUST remove one trailing `/`
  from `PIC_TOKENS_URL` and then append the route (`<PIC_TOKENS_URL>/chat/completions`).
  The path of `PIC_TOKENS_URL` is host-defined.
- Every route requires the run's credential, `PIC_AUTH_TOKEN`, as an
  `Authorization: Bearer <token>` header. The broker MUST verify it exactly as the
  RT server verifies it. A missing, revoked, expired, or unknown token is `401`.
- Errors use the OpenAI error shape, `{ "error": { "message": string, "type":
  string } }`. The `type` values of this spec are in [Errors](#errors). An error
  about one field of the request also has `param`, the name of that field. The
  `message` MUST NOT contain request content (messages, prompts, images, the
  text to speak, tool arguments, or the token); it names only alias names, model ids, types, and
  field names.

## Model aliases

An agent's `agent.json` declares its models in `runtime.model`, either as one model
or as named aliases ([file-format.md](file-format.md) §5.1). Each alias has a type:
`llm` (text models, served on `POST /chat/completions`), `image` (image models,
served on the [image routes](#image-routes)), `speech` (text-to-speech models,
served on the [speech route](#the-speech-route)) or `systemone` (typed-decision
models, served on [the SystemOne route](#the-systemone-route)). At launch the host pins every alias to one model it
serves. It keeps an optional alias it could not pin as **unavailable**. A manifest
in the single form has exactly one alias, `default`.

The broker MUST NOT serve a model that is not pinned to one of the run's aliases.
The run's pinned aliases are the only allowlist: a model id in a request is never
served only because the host could serve it.

Read the run's aliases from [PIC information](RuntimeMCP.md#pic-information)
(`pic://info/v3`, `models`). References below to `rt://info` `config.models` and
`config.model` mean `models` and `models.default` respectively for v3.

A request names an alias, so the model cannot tell from it which model serves it.
A client SHOULD tell the model the `id` of the model that serves it, as `rt://info`
reports it, on every turn starting with the first, for example in the system
prompt. While the id stays the same, the client SHOULD send the same text, byte for
byte, so a prompt cache keeps matching.

## Model switches

A host MAY change the model pinned to an `llm` alias while a run is live, for
example when the person using the agent picks another model between turns. This
is a **switch**. The new model has the alias's type and every capability the alias
requires. It applies to the next request that names the alias, and `rt://info`
shows it from then on. Only an `llm` alias is switched: a host MUST NOT change
the model pinned to a `systemone`, `image` or `speech` alias while the run is live, so
the alias's request schemas hold for the whole run, and so does a voice that
the agent chose. The [chat request schema](#the-chat-request-schema) of an
`llm` alias belongs to its pinned model, so a switch can change it.

A model id therefore does not name an alias for the whole run. A client:

- MUST address an `llm` alias by its name when the run has more than one `llm`
  alias, and SHOULD do so always. The `default` alias's name is `default`.
- MUST read the model facts it uses (the model `id`, capabilities, limits, and
  request schema) from `rt://info` at every turn start
  ([RuntimeMCP.md](RuntimeMCP.md#the-rtinfo-resource)), not only at startup.

## Resolving `model`

For a request whose `model` is `m`, on a route of type `T`, the broker MUST
resolve `m` as follows. The run's aliases are the aliases its manifest declares,
whether or not the launch could pin them; a manifest with no model block has one
alias, `default`.

1. If `m` is the name of one of the run's aliases, the broker serves that alias's
   pinned model.
   - If the alias's type is not `T`: `400`, type `model_type_mismatch`.
   - If the alias is unavailable: `404`, type `model_alias_unavailable`.
2. Otherwise, on the `llm` route (`POST /chat/completions`) of a run with exactly
   one `llm` alias, the broker serves that alias, whatever `m` is. A harness that
   knows nothing about aliases keeps working. If the alias is unavailable: `404`,
   type `model_alias_unavailable`.
3. Otherwise, while no alias of the run has been switched, if `m` equals the
   pinned model id of an alias of type `T`, the broker serves that model. This
   rule keeps clients that send the id they read from `rt://info` working. It
   ends at the run's first switch, because a model id then no longer names one
   alias.
4. Otherwise: `400`, type `unknown_model_alias`. The message lists the run's
   aliases of type `T`, and after a switch it says to address model aliases by
   name.

The request the broker sends upstream carries the pinned model, and the broker
SHOULD attribute usage to the pinned model, never to the alias or to the
requested string.

## `POST /chat/completions`

The OpenAI Chat Completions API. The broker relays the request to the pinned
model with `model` replaced, and relays the response. It MUST accept, and relay
with their OpenAI meaning, at least the request fields below. A client that wants
to run on any conforming broker uses only these:

| Field | Notes |
| --- | --- |
| `model` | Resolved by the rules above. Required. |
| `messages` | Roles `system`, `user`, `assistant`, and `tool`. `content` is a string, or an array of parts: `{ "type": "text", "text" }`, `{ "type": "image_url", "image_url": { "url": "data:<media type>;base64,<data>" } }`, `{ "type": "input_audio", "input_audio": { "data": "<base64>", "format": "wav" \| "mp3" } }`, and `{ "type": "file", "file": { "filename"?, "file_data": "data:<media type>;base64,<data>" } }`. Media and file parts MUST be inline base64 data: a broker does not fetch remote URLs or resolve `file_id`s for an agent. An assistant message MAY carry `tool_calls` (`{ id, type: "function", function: { name, arguments } }`, where `arguments` is a JSON string); a `tool` message carries `tool_call_id`. A client MUST NOT send an `image_url`, `input_audio`, or `file` part unless the model has the `vision`, `audio_input`, or `file_input` capability in `rt://info`, respectively. |
| `tools` | `{ "type": "function", "function": { "name", "description", "parameters", "strict"? } }`, where `parameters` is a JSON Schema and `strict` (boolean) asks for schema-constrained tool arguments. |
| `tool_choice` | `"auto"`, `"none"`, `"required"`, or `{ "type": "function", "function": { "name" } }`. |
| `parallel_tool_calls` | `true` or `false`. A broker whose upstream cannot disable parallel tool calls MAY ignore `parallel_tool_calls` rather than refusing the request. |
| `response_format` | `{ "type": "text" }`, `{ "type": "json_object" }`, or `{ "type": "json_schema", "json_schema": { "name", "description"?, "schema", "strict"? } }`. A broker MAY refuse `json_object` or `json_schema` with `400` when the pinned model does not support it. |
| `reasoning_effort` | `"none"`, `"minimal"`, `"low"`, `"medium"`, `"high"`, or `"xhigh"`. Controls how much reasoning the model spends. The broker MUST translate `reasoning_effort` to the upstream's reasoning parameter. If the pinned model does not support reasoning, or does not support the requested level, the broker SHOULD clamp to the nearest supported level (or ignore it on a non-reasoning model) rather than refusing the request, so live model switches keep working. |
| `max_completion_tokens`, `max_tokens` | Output token limit, as `rt://info` `config.model.maxTokens` suggests. The broker MUST accept both and translate to whichever field the pinned model's upstream accepts. A client SHOULD prefer `max_completion_tokens` and SHOULD NOT send both in the same request. |
| `temperature`, `top_p`, `stop`, `seed` | Sampling controls (`temperature` as `rt://info` `config.model` suggests; `top_p` in `0`–`1`; `stop` as a string or array of up to 4 strings; `seed` as an integer for best-effort reproducibility). A broker MAY ignore `seed` when the pinned model does not support it. |
| `stream` | `true` or `false`. |
| `stream_options` | `{ "include_usage": true }` asks for a final chunk that carries `usage`. |

The broker SHOULD pass every other field to the upstream unchanged (for example a
provider-specific `reasoning` object, which `rt://info` `config.model.reasoning`
can supply). A client SHOULD NOT send both `reasoning_effort` and `reasoning` in
the same request. The broker MAY refuse an unrecognized field that the pinned
model does not support with `400`.

The response is the OpenAI response:

- With `stream: true`, the body is a `text/event-stream` of `data: <chunk JSON>`
  events ending with `data: [DONE]`. A chunk's `choices[0].delta` can carry
  `content`, reasoning text (`reasoning_content` or `reasoning`), and
  `tool_calls` deltas keyed by `index` (with `id` and `function.name` on the
  first delta of a call, and `function.arguments` text spread over deltas);
  `choices[0].finish_reason` ends the choice. With `include_usage`, a final
  chunk carries `usage`.
- With `stream: false`, the body is one JSON object whose `choices[0].message`
  carries `content`, optional reasoning text (`reasoning_content` or
  `reasoning`), and `tool_calls`, and whose `usage` carries the token counts.
- `usage` carries `prompt_tokens` and `completion_tokens`, and MAY carry
  `total_tokens`, `prompt_tokens_details` (`{ cached_tokens? }`), and
  `completion_tokens_details` (`{ reasoning_tokens? }`). A broker SHOULD relay
  `prompt_tokens_details` and `completion_tokens_details` when the upstream
  reports them.

A broker SHOULD relay reasoning text as `reasoning_content` (or unchanged as
`reasoning` when the upstream sends that); a client that shows reasoning SHOULD
accept both `reasoning_content` and `reasoning`.

### The chat request schema

An available `llm` alias has a **request schema** in `rt://info`, in the alias's
`requestSchemas`, under the key `chat/completions`
([RuntimeMCP.md](RuntimeMCP.md#request-schemas)). It states the values that the
host accepts for the pinned model in each field it names: the most output
tokens, the temperature range, the message shapes, and whether the model takes
images and tools. A host that does not know the pinned model's facts MAY send no
chat schema; the alias's requests then have only the rules above.

The chat schema has one difference from the schemas of the image and speech
routes: its root has `additionalProperties: true`. Chat clients send many
fields that this spec does not list (`store`, provider extensions), and the
broker passes them on. So:

- The broker MUST refuse a body that is not valid against the alias's chat
  schema, with `400`, type `invalid_request_error`. The error's `param` names
  the top-level field at fault (`messages` for a fault inside a message).
- A field that the schema does not name is valid against it. The broker passes
  it on, or refuses it as the rules above allow.
- The broker checks the body after it resolves `model`, as if `model` were the
  alias's name, whatever the request sent (rule 2 and rule 3 included).
- The schema belongs to the model pinned when the request arrives. A
  [switch](#model-switches) can change it between turns.

The chat schema names these fields:

| Field | Values |
| --- | --- |
| `model` | The alias's name. Required. |
| `messages` | At least one message. Required. A message has one shape for each `role`: `system`, `developer`, `user`, `assistant` or `tool`. `content` is a string or an array of parts. A part is a text part; a part of a `user` message can also be an `image_url` part when the model has `vision`, an `input_audio` part (`data` base64 and `format` `"wav"` or `"mp3"`) when the model has `audio_input`, and a `file` part (`file_data` base64 `data:` URL and optional `filename`) when the model has `file_input`. An image part's `url` is a `data:` URL with base64 data. An `assistant` message can have `content` `null` and `tool_calls`. A `tool` message has `tool_call_id`. Each message and each part has `additionalProperties: true`, so a key such as `name` or `cache_control` is valid. |
| `tools` | With the `tool_use` capability, an array of function tools (with optional boolean `strict`). Without it, an empty array only: the model takes no tools. |
| `tool_choice` | `"auto"`, `"none"`, `"required"`, or `{ "type": "function", "function": { "name" } }`. |
| `parallel_tool_calls` | A boolean. |
| `response_format` | `{ "type": "text" }`, `{ "type": "json_object" }`, or `{ "type": "json_schema", "json_schema": { "name", "description"?, "schema", "strict"? } }`. |
| `stream`, `stream_options` | As in the table above. |
| `max_tokens`, `max_completion_tokens` | The most output tokens of one request: an integer of 1 or more. The schema's `maximum` is the most that the host allows for the model. `max_completion_tokens` is OpenAI's newer name for the same limit. |
| `temperature` | A number. The schema's `minimum` and `maximum` are the range that the host accepts. |
| `top_p` | A number from `0` to `1`. |
| `stop` | A string, or an array of 1 to 4 strings. |
| `seed` | An integer. |
| `reasoning` | How the model reasons, as an object: `effort` (`none`, `minimal`, `low`, `medium`, `high` or `xhigh`), `max_tokens` (the most reasoning tokens, with the same `maximum` as `max_tokens`), `exclude` and `enabled` (booleans). A model that does not reason can ignore it. |
| `reasoning_effort` | One of the values of `reasoning.effort`, as a top-level field. |

A host MAY name more fields, each with a `description`. The schema has no
`default`: an absent field has its OpenAI meaning. `maxTokens`, `temperature`
and `reasoning` in `rt://info` are the values that the host suggests, and they
are valid against the schema.

## The SystemOne route

A host MAY serve typed decisions on `POST /systemone`. A host without the
route cannot pin a `systemone` alias. A required alias then fails launch and
an optional one is unavailable. [Resolving `model`](#resolving-model) applies
with type `systemone`. The broker MUST NOT log state, questions or answers.

Request:

```json
{
  "model": "triage",
  "state": "Help! My payouts have been failing for 3 days.",
  "questions": {
    "department": { "type": "choice", "instructions": "Which team should handle this?",
      "criteria": { "billing": "Payments, refunds", "technical": "Bugs, outages" } },
    "refund_requested": { "type": "noul", "instructions": "Does the customer ask for money back?" },
    "severity": { "type": "score", "instructions": "How severe?", "criteria": ["Cosmetic", "Degraded", "Blocking"] }
  }
}
```

- `model` (string) MUST be present. `state` MUST be present (any JSON value).
  `questions` MUST be an object of one question or more, keyed by the names the
  agent chooses for them.
- A question is one of three types. Each has `type` and `instructions` (a
  string of one character or more):
  - `noul`: a yes/no question. The answer is P(yes).
  - `choice`: one of the options in `criteria`, an object of 2 to 255 options,
    each a name with a string that says what it means.
  - `score`: a level of the ordinal rubric in `criteria`, an array of 2 to 10
    strings, lowest first.
- The root and questions are open to extra fields. A client MUST NOT rely
  on a provider extension. The host controls routing and retention.

### Media in state

Only direct elements of the `state` array can be media. Use plain strings
for text. An object in that array with one of the four `type` values below
is a media part, even if malformed. Other JSON remains data. For example,
a client can send this request to a model with `vision` (base64 abbreviated).

```json
{
  "model": "triage",
  "state": [
    "Photo of a returned screen",
    { "type": "image_url", "image_url": { "url": "data:image/png;base64,..." } }
  ],
  "questions": { "damaged": { "type": "noul", "instructions": "Is the screen cracked?" } }
}
```

A part has exactly two fields, `type` and an object with the same name as
the type. The table gives the fields of that object.

| Type | Required capability | Fields |
| --- | --- | --- |
| `image_url` | `vision` | `url` is a PNG, JPEG or WebP data URL |
| `input_audio` | `audio_input` | `data` is raw base64 and `format` is `wav` or `mp3` |
| `video_url` | `video_input` | `url` is an MP4 video data URL |
| `file` | `file_input` | `file_data` is a PDF data URL and `filename` is an optional string |

All media MUST be inline base64. A broker MUST NOT fetch a remote reference
or let a provider fetch one. A client MUST use only the media allowed by the
pinned model. The broker MUST reject malformed or unsupported parts before
forwarding the request, with `400 invalid_request_error` and `param: "state"`.
A provider that reads media in other positions MUST NOT receive media there.

### The SystemOne request schema

An available alias carries `requestSchemas.systemone` in
[`rt://info`](RuntimeMCP.md#request-schemas). The root has `additionalProperties: true`. It requires `model` (the alias name), `state` and `questions`. The
`items` of `state` allow ordinary data and only the media parts the pinned
model supports. The `additionalProperties` of `questions` allow the three
question types above. After resolution, the broker checks the body with
`model` set to the alias name. A schema violation is `400 invalid_request_error`
with `param` set to the top-level field at fault.

### The SystemOne response

Return an `answers` map keyed by question name. Each answer has the question
type and a field of that name. A choice or score includes probabilities by
option or zero-based level. The broker MAY include the upstream model ID,
usage in input and output tokens and extra provider fields. For example:

```json
{
  "model": "example/decision-model",
  "answers": {
    "department": { "type": "choice", "choice": "technical",
      "probabilities": { "billing": 0.08, "technical": 0.92 }, "confidence": 0.82 },
    "refund_requested": { "type": "noul", "noul": 0.93 },
    "severity": { "type": "score", "score": 1.43, "confidence": 0.35,
      "probabilities": { "0": 0.0, "1": 0.57, "2": 0.43 } }
  },
  "usage": { "input_tokens": 312, "output_tokens": 48 }
}
```

## Image routes

`POST /images/generations` makes images from a text prompt. `POST /images/edits`
makes images from a text prompt and input images. Both serve `image` aliases in
the shape of the OpenAI Images API, so a client of that API works with a change
of its base URL. A broker that pins an `image` alias MUST serve
`POST /images/generations` for it, and `POST /images/edits` when the alias has
the `edit` capability.

`model` is resolved by the rules of [Resolving `model`](#resolving-model) with
route type `image`. Rule 2 applies only to the `llm` route, so a request names
its alias (or, by rule 3, the pinned id).

### Request schemas

Image models differ in the sizes, qualities and formats they make. So the broker
states what it accepts for each alias: an available `image` alias has one
**request schema** for each route in `rt://info`, in the alias's
`requestSchemas`, under the keys `images/generations` and `images/edits`
([RuntimeMCP.md](RuntimeMCP.md#request-schemas)). A request schema is a JSON
Schema of the route's JSON body.

**The request schema is the contract.** The broker MUST accept a request whose
body is valid against the alias's schema for the route and obeys the
[rules outside the schema](#rules-outside-the-schema). It MUST refuse any other
body with `400`, type `invalid_request_error`, and the error's `param` names the
field at fault. The schema has `additionalProperties: false` at its root, so the
broker refuses a field that the schema does not name. An absent field has the
value of its `default` in the schema.

The broker checks the body after it resolves `model`. The schema's `model` is the
alias's name, and a request that names the pinned id is checked as if it named
the alias.

A client reads the schemas at turn start, with the other model facts. It can use
a schema's `properties` as the parameters of a tool, so that its model sees the
valid values.

### Request fields

These are the fields of this spec, for both routes. A schema has a field only
when the broker serves it for the alias, and it gives the values the broker
accepts.

| Field | Meaning |
| --- | --- |
| `model` | The alias. Required. |
| `prompt` | What to make, as text. Required. |
| `n` | How many images to make: an integer of 1 or more, default 1. The schema's `maximum` is the most the broker makes for one request. |
| `size` | `"auto"`, or `"<W>x<H>"` in pixels. The schema lists the sizes that the model makes exactly. For another size, the broker makes the nearest size that the model can make. The response says which size was made. |
| `quality` | `"auto"`, `"low"`, `"medium"` or `"high"`. |
| `output_format` | `"png"`, `"jpeg"` or `"webp"`. |
| `background` | `"auto"`, `"opaque"` or `"transparent"`. |
| `response_format` | `"b64_json"`, the only value in this version: the images come back in the response body. |

`POST /images/edits` has one more field:

| Field | Meaning |
| --- | --- |
| `images` | The input images, in the order the prompt refers to them: an array of `{ "image_url": string }`. Required. The schema's `maxItems` is the most the broker accepts. Each `image_url` is a `data:` URL with the base64 data of a PNG, JPEG or WebP image (`data:image/png;base64,iVBORw0KGgo...`). No other URL is valid in this version, and the `pattern` of `image_url` in a schema allows nothing else. A broker does not fetch an image for an agent: a fetch would let an agent whose sandbox has no internet reach a URL of its choice. |

`mask` is not a field in this version.

A host MAY serve more fields for a model (for example `seed`). It adds each one
to that alias's schema, with a `description`. A field that the schema does not
name never reaches the model.

### Multipart edits

`POST /images/edits` also accepts a `multipart/form-data` body, the form that
OpenAI clients send. The broker reads the form into the JSON body, and then
treats it as that body:

- Each file part named `image` or `image[]` is one item of `images`, in the
  order of the form, as a `data:` URL of the part's content type and bytes.
- Each other part is the field of its name. A part whose field has type
  `integer` in the schema is read as a decimal integer.

A form with a part that the schema does not name (for example `mask`) is refused
like a JSON body with that field.

### Rules outside the schema

Three rules are not in a request schema, because the request schema profile
([RuntimeMCP.md](RuntimeMCP.md#request-schemas)) cannot express them. The broker
enforces them, and the schema's `description` text states each one where it
applies.

1. `background: "transparent"` needs an output format that has transparency:
   `png` or `webp`, given in the request or by default. With another format the
   request is `400`, and `param` is `background`.
2. An input image has at most the number of bytes the host allows. A larger one
   is `400`, and `param` is `images`. A host states its limit in the
   `description` of `images`.
3. A `size` that the schema accepts but that the model cannot make exactly is
   not an error: the broker makes the nearest size that the model can make. The
   host decides which size is nearest. It SHOULD keep the aspect ratio first,
   and the number of pixels second.

### Response

The response has the shape of the OpenAI Images response:

```json
{
  "created": 1764720000,
  "data": [{ "b64_json": "iVBORw0KGgo..." }],
  "size": "1536x1024",
  "output_format": "png"
}
```

- `created` is the time the images were made, in Unix seconds.
- `data` has 1 to `n` items. Each has the bytes of one image, as base64, in
  `b64_json`. It has fewer than `n` items only when the model made fewer, or
  when a safety check removed some. A request that gives no image is an error,
  never an empty `data`.
- `size` is the size of the images in `data`, as `"<W>x<H>"`, and
  `output_format` is their format. Both say what was made, which can differ from
  what the request asked for (rule 3).
- `usage`, when present, has the OpenAI token counts (`input_tokens`,
  `output_tokens`, `total_tokens`). A broker sends it only when the upstream
  reports them.

A broker SHOULD keep the provenance metadata of an image (C2PA) as the model
made it.

### Idempotency

An image request costs money and can take minutes, so a client must be able to
send it again without a second charge. The broker MUST honor the
`Idempotency-Key` request header on both routes. A key is 1 to 255 visible ASCII
characters that the client chooses. It is scoped to the run.

The broker **accepts** a request when it starts to make images for it. A request
that the broker refuses before that (a body the schema refuses, a policy
refusal, `429`) does not use its key.

When a request has a key that an accepted request of the run already has:

- If the route and the body are the same as the first request's, the broker does
  not make images again:
  - While the first request is in progress: `409`, type
    `generation_in_progress`, with a `Retry-After` header.
  - After it succeeded: the response of the first request, with the same images.
    The run is not charged again.
  - After it failed: the error of the first request. A new attempt needs a new
    key.
- If the route or the body is different: `422`, type `idempotency_key_reused`.

Two bodies are the same when they are equal as JSON values. A multipart form is
compared after it is read into its JSON body.

The broker MUST keep the result of a request for at least 1 hour after the
request completed. After the broker drops the result, a request with the key is
`410`, type `generation_expired`, while the broker still knows the key. A broker
SHOULD know a key for at least 24 hours after its request completed. A request
with a key that the broker no longer knows is a new request.

After the broker accepts a request, it SHOULD complete it even if the client
closes the connection, so that a later request with the same key gets the
images.

A `504 upstream_timeout` does not always end a request that has a key. The
broker MAY continue the request after that answer, and a later request with the
key then gets `409`, the images, or the error that ended the request.

A request without the header is always a new request.

A client SHOULD send a key with every image request. With a key, it MAY send the
request again, with the same key and the same body, after a network fault, after
`409` (when `Retry-After` has passed), after `429` and after `5xx`. If the
answer is the error of the first attempt again, the request failed, and a new
attempt needs a new key.

A client makes a key that is the same each time it sends one request again, and
that no other request of the run has. The id that a model gives a tool call is
not enough alone, because some model providers repeat these ids. A hash of the
session, the turn, the tool call and the request body is a key that works.

## The speech route

`POST /audio/speech` converts text to audio. The `speech` model type
means text-to-speech (TTS) only. It does not imply support for
speech-to-text (STT). The route serves `speech` aliases in the shape of
the OpenAI speech API, so a client of that API works with a change of its base
URL. A broker that pins a `speech` alias MUST serve the route for it.

`model` is resolved by the rules of [Resolving `model`](#resolving-model) with
route type `speech`. Rule 2 applies only to the `llm` route, so a request names
its alias (or, by rule 3, the pinned id). Rule 3 ends at the run's first switch
of any alias, so a client SHOULD always send the alias name.

The smallest valid request has only `model` and `input`:

```json
{ "model": "narrator", "input": "Your build passed. Three warnings, no errors." }
```

A broker MUST serve it for every available `speech` alias. So a host pins only
a model that it can give a voice to when a request names none.

### The request schema

Speech models differ in their voices, their limits and what they can be told.
So the broker states what it accepts for each alias: an available `speech`
alias has one **request schema** in `rt://info`, in the alias's
`requestSchemas`, under the key `audio/speech`
([RuntimeMCP.md](RuntimeMCP.md#request-schemas)).

**The request schema is the contract**, as on the [image routes](#request-schemas).
The broker MUST accept a request whose body is valid against the alias's schema.
It MUST refuse any other body with `400`, type `invalid_request_error`, and the
error's `param` names the field at fault. The schema has
`additionalProperties: false` at its root, so the broker refuses a field that
the schema does not name. An absent field has the value of its `default` in the
schema.

The broker checks the body after it resolves `model`. The schema's `model` is the
alias's name, and a request that names the pinned id is checked as if it named
the alias.

### Request fields

These are the fields of this spec. A schema has a field only when the broker
serves it for the alias, and it gives the values the broker accepts.

| Field | In the schema | Meaning |
| --- | --- | --- |
| `model` | Always | The alias. Required. |
| `input` | Always | The text to speak. Required. The schema's `maxLength` is the most the broker accepts, in Unicode code points (as JSON Schema counts length). A host MUST state it. It is the host's limit: at most what the model takes, and no more than the host can make into speech in the time and size it allows. |
| `voice` | When the client can choose | One of the voices in the schema's `enum`, which has at most 256. `default` is the voice of a request without `voice`, when the host can name it. Without this field in the schema, the client cannot choose: the request has the model's voice. `rt://info` has the facts about each voice ([RuntimeMCP.md](RuntimeMCP.md#speech-aliases)). |
| `speed` | Always | A multiplier of the speed; `1` is the model's normal speed. The schema's `minimum` and `maximum` are the range. For a model with no speed control, the schema allows only `1`. |
| `instructions` | With the `instructions` capability | How to say the text, in plain language (`"Calm and brief."`). |
| `timestamp_granularities` | With the `timestamps` capability | `["word"]`, the only value in this version. It changes the [response](#the-speech-response) to JSON with the time of each word. |
| `response_format` | Always | `"wav"`, the only value in this version. |

`stream_format` is not a field in this version, so a broker refuses it like any
field that the schema does not name.

A host MAY serve more fields for a model. It adds each one to that alias's
schema, with a `description`. A field that the schema does not name never
reaches the model.

### The speech response

The response is a WAV file, with `Content-Type: audio/wav`: RIFF `WAVE` with
16-bit signed little-endian PCM (format tag 1, 16 bits for each sample). The
sample rate and the number of channels are the model's, and the file's header
states them. A client reads them there, and MUST NOT assume one channel or one
rate.

A request with `timestamp_granularities` gets `application/json` instead:

```json
{
  "media_type": "audio/wav",
  "audio": "UklGRiQAAABXQVZF...",
  "words": [
    { "text": "Your", "start": 0.0, "end": 0.21 },
    { "text": "build", "start": 0.24, "end": 0.55 }
  ]
}
```

- `audio` is the same WAV file, as base64, and `media_type` is `audio/wav`.
- `words` has the words in the order they are spoken. `start` and `end` are in
  seconds from the start of the audio.

The route has no `Idempotency-Key`: a request made again is fast, costs little,
and changes nothing that the broker keeps.

## `GET /models`

Returns an OpenAI model list. It requires the token like every other route:

```json
{
  "object": "list",
  "data": [
    { "id": "fast", "object": "model", "type": "llm", "owned_by": "session",
      "pinned": "deepseek/deepseek-v4-flash", "available": true, "capabilities": ["tool_use"] },
    { "id": "vision", "object": "model", "type": "llm", "owned_by": "session",
      "pinned": null, "available": false, "capabilities": [] },
    { "id": "art", "object": "model", "type": "image", "owned_by": "session",
      "pinned": "example/image-model", "available": true, "capabilities": ["edit"] },
    { "id": "narrator", "object": "model", "type": "speech", "owned_by": "session",
      "pinned": "example/speech-model", "available": true, "capabilities": ["instructions"] },
    { "id": "anthropic/claude-sonnet-5", "object": "model", "type": "llm",
      "owned_by": "agency", "capabilities": ["tool_use", "vision"] }
  ]
}
```

- Each entry MUST include a `capabilities` array of strings from the
  [model type's vocabulary](file-format.md). List only capabilities
  the broker can serve. An empty array means the broker advertises none.
  Clients reading older responses MUST treat a missing field as unknown.
- For a session alias, the array MUST match the capabilities in
  [PIC session information](RuntimeMCP.md#pic-information) for the same
  binding. It describes the current model, including capabilities beyond
  the manifest's requirements. An unavailable alias has an empty array.
  After a [model switch](#model-switches), the next list MUST reflect the
  new binding.
- The run's aliases come first, each with `owned_by: "session"`, its `type`, its
  `pinned` model id, and `available`. An unavailable alias is listed with
  `pinned: null` and `available: false`, so a client can tell it from a name the
  manifest never declared.
- The models the host can serve follow, each with its `type`. Their `owned_by` is a
  host-defined string other than `"session"`; a host need not name the upstream
  provider. Listing a model here does not make it servable to this run: only the
  run's aliases are (see [Model aliases](#model-aliases)).
- An alias entry's `id` is the alias name. If an alias has the same name as a
  model id, both entries are listed; a request resolves by the rules above, where
  the alias wins.

## Errors

| Status | `type` | When |
| --- | --- | --- |
| 400 | `invalid_request_error` | The body is not JSON, or a required field is missing or invalid, or the body is not valid against the alias's [chat request schema](#the-chat-request-schema). `param` names the field. |
| 400 | `unknown_model_alias` | `model` names no alias, the run has more than one alias of the route's type (or the route is not `llm`), and rule 3 of [Resolving `model`](#resolving-model) does not apply. |
| 400 | `model_type_mismatch` | `model` names an alias of another type. |
| 401 | `invalid_request_error` | The token is missing, revoked, expired, or unknown. |
| 404 | `model_alias_unavailable` | `model` names an optional alias the launch could not pin. |
| 400 | `context_length_exceeded` | On `POST /chat/completions` or `POST /systemone`: the broker found that the upstream refused the request because it is longer than the model's context window (see below). The `message` contains `context_length_exceeded`, so a client that reads only the message can find it. |
| 400, 413, 422 | `upstream_error` | On `POST /chat/completions` or `POST /systemone`: the upstream refused the request for any other reason, or the broker did not find a context overflow in the refusal. |
| 429 | `upstream_error` | On `POST /chat/completions` or `POST /systemone`: the upstream is rate limited. The response has `Retry-After` when the upstream gave a delay in whole seconds, from 0 to 99,999. |
| 502 | `upstream_error` | On `POST /chat/completions` or `POST /systemone`: the upstream answered with any other error. |
| 504 | `upstream_timeout` | On `POST /chat/completions` or `POST /systemone`: the upstream timed out. |

On every route, an upstream error reply has only the broker's own body. The
broker MUST NOT relay the upstream's body, its error message, or its response
headers, other than the `Retry-After` of a `429` described above: they can
name the host's upstream account, its routing, and its infrastructure. To find
a context overflow, a broker SHOULD read the upstream's refusal, but it answers
with its own fixed message. The upstream's text is not a fixed format, so a
broker can miss an overflow; then the answer is `upstream_error`. A client that
compacts and retries on `context_length_exceeded` cannot rely on getting it
for every overflow.

The [image routes](#image-routes) also have these:

| Status | `type` | When |
| --- | --- | --- |
| 400 | `invalid_request_error` | The body is not valid against the alias's request schema, or it breaks a [rule outside the schema](#rules-outside-the-schema). `param` names the field. |
| 400 | `model_capability_missing` | `POST /images/edits` names an alias that does not have the `edit` capability. |
| 400 | `moderation_blocked` | A safety check refused the prompt, an input image, or every image that was made. |
| 409 | `generation_in_progress` | An earlier request with the same `Idempotency-Key` is in progress. The response has `Retry-After`. |
| 410 | `generation_expired` | The broker no longer keeps the result of the request that had this `Idempotency-Key`. |
| 422 | `idempotency_key_reused` | The `Idempotency-Key` belongs to a request with another route or body. |
| 422 | `no_image_generated` | The model made no image and gave no reason. |
| 502 | `upstream_error` | The model's provider failed. The broker does not relay the provider's status or body. |
| 504 | `upstream_timeout` | The model did not finish in the time the host allows. |

The [speech route](#the-speech-route) also has these:

| Status | `type` | When |
| --- | --- | --- |
| 400 | `invalid_request_error` | The body is not valid against the alias's request schema. `param` names the field. |
| 502 | `upstream_error` | The model's provider failed, or gave audio that the broker cannot make into the response. The broker does not relay the provider's status or body. |
| 504 | `upstream_timeout` | The model did not finish in the time the host allows. |

A host MAY refuse a request for a reason of its own policy (for example billing)
with another status and `type`; Agency's are in [agency.md](agency.md#model-broker).
A client SHOULD retry only `429` and `5xx`, and only before it has read the first
byte of a streamed response.

## Extensions

A host MAY serve more routes under `PIC_TOKENS_URL`.
