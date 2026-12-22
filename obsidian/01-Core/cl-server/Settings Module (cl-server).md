---
tags: [core, cl-server, module]
---

# Settings Module (cl-server)

> What the settings routes do: describe the settings in effect, and change the saved ones.

## What it does

Backs the settings routes. It describes the settings in effect, changes the saved ones, tests the chosen embedder and lists the models its server offers. A description never holds a secret. A key shows as unset, saved, given by the environment, or unreadable, with the last characters of a saved one. A setting whose environment variable is set cannot be changed here, because the variable wins.

## Source

- `crates/cl-server/src/settings.rs` — module `cl_server::settings`

## How it works

`resolved` merges the saved settings file with the environment into a `Resolved`. `describe` walks every known key and reports its value, source, default and the environment variable that sets it. `env_name` finds that variable: the `CODELORE_` name, or the older `CODEWIKI_` name when only that one is set; a blank variable counts as unset. `describe` also adds the provider options and the name of the embedder the settings select, or the problem that stops one (`user_message`).

`change` takes the settings lock and reads the body as sections that hold fields. For each field it checks the key exists and the environment does not set it (the refusal names the variable that set it, a legacy one too), then `apply` does the work. `null` or empty text clears a setting. Plain text goes through `checked`: a provider must be on the known list, and an address must start with http:// or https://, with the end slash removed. A secret takes `{"set": ...}` or `{"remove": true}`, and saving one fails when the system cannot store secrets. All changes happen inside `settings::update`, so one bad field leaves everything unchanged. If an embedder key changed, the new settings go to `Host::configure_embedder`; a test replaces that hook.

`test_embedder` embeds one word with `probe`. On success it calls `resume`, so documents that wait for vectors get embedded. A failure, or semantic search being off, comes back as `ok: false` with a readable error.

`embed_models` lists the provider's models and never fails: an unreachable server shows as `reachable: false` with a problem. `listing_problem` words it: when the request did not get through (refused, reset, timed out, host not found), it says "llama.cpp does not answer at http://..." and logs the raw cause at debug level. Other errors keep their text.

## Items

- `const EMBEDDER_KEYS: [Key; 12]` — settings that decide which embedder semantic search uses.
- `const ADDRESS_KEYS: [Key; 6]` — settings that hold the address of a server.
- `pub(crate) fn resolved(state: &AppState) -> Resolved` — the settings in effect for this server.
- `selected` — the name of what the settings select, or why they select nothing usable.
- `fn env_name(env: fn(&str) -> Option<String>, key: Key) -> String` — the variable that sets `key` under the environment `env` reads, as `Resolved` reads them: a blank one counts as unset, and the legacy `CODEWIKI_` name stands in for the `CODELORE_` one only when that one is not set. The setting's own name when neither is.
- `pub(crate) fn describe(state: &AppState) -> Value` — every setting with its value in effect and where that comes from.
- `fn test_result(name: Option<String>, outcome: Result<Value>, started: Instant) -> Value` — what a test of a provider found: `ok`, the provider's name, and either how long it took (with `extra`, what the answer showed) or its error.
- `pub(crate) fn test_embedder(state: &AppState) -> Value` — have the chosen embedder embed one word. On success `dimensions` is the length of its vectors, and documents that still wait for a vector are embedded again: a job that failed stays failed until something tries, and a Test that succeeds is that try. Called in a blocking task of a handler.
- `pub(crate) fn embed_models(state: &AppState) -> Value` — the models the chosen provider offers, for a page that lets a person pick one. `models` is null when the provider lists none; `reachable` is false when the server did not answer, and `problem` says why.
- `fn listing_problem(provider: Option<&str>, resolved: &Resolved, error: &Error) -> String` — what a person reads when the chosen server could not list its models. A request that did not get through (refused, reset, timed out) says the server does not answer, in place of the client's own words; the raw cause goes to the debug log. Any other error keeps its text.
- `fn checked(key: Key, value: &str) -> Result<String>` — A value that passed the checks of its setting, as it is saved.
- `fn apply(saved: &mut Settings, key: Key, value: &Value) -> Result<()>` — apply one field of a change. `null` clears a setting. A plain setting takes text; a secret takes `{"set": "<secret>"}` or `{"remove": true}`.
- `pub(crate) fn change(state: &AppState, body: &Value) -> Result<Value>` — change the saved settings named in `body`, an object of sections holding fields, and return the new description. Fields not named stay as they are. One field that cannot be applied leaves everything unchanged.

## Depends on

- [[Settings Module (cl-core)]] — uses `ALL`, `EMBED_MODEL`, `EMBED_PROVIDER`, `LEMONADE_KEY`
- [[cl-embed]] — uses `PROVIDERS`, `from_settings`, `list_models_in`
- [[Error]] — uses `Error`, `invalid`, `user_message`
- [[Resolved]] — uses `Resolved`, `from_parts`, `secret_state`
- [[Key]] — uses `Key`, `path`
- [[Env Module]] — uses `set_name_with`
- [[Error Module]] — uses `Result`
- [[Secret Module]] — uses `available`

## Used by

- [[Settings Module (api)]] — from `embed_models`, `read_settings`, `test_embedder`, `write_settings`
- [[cl-server]] — from `serve`

## Tested by

- [[Tests of cl-server (api.rs)]] — `crates/cl-server/tests/api/repos.rs`
- [[Tests of cl-server]] — `crates/cl-server/tests/embed_job.rs`

```sh
cargo test -p cl-server --test api
cargo test -p cl-server --test embed_job
```

## What the tests protect

The settings routes are tested through the in-process router, with a stand-in HTTP server for the embedder and a closed port for the "down" case. The tests live in `crates/cl-server/tests/api/settings.rs`; `crates/cl-server/tests/api/repos.rs` does not touch settings, and the job program reaches them through the Test route. In the API tests the host's `configure_embedder` does nothing, so a saved setting is checked in what the routes report, not in what the process embeds with.

What the tests hold in place:

- Settings need the token and start at the defaults. The old built-in writer's settings are gone and its routes answer not found.
- A saved setting is reported and takes effect; a saved key is never shown (on Windows).
- A change that cannot be applied changes nothing, even if other fields in the body were fine.
- A setting given by the environment cannot be changed. One given by its old `CODEWIKI_` variable counts the same, and the refusal names that variable. A built-in embedder named by the environment is reported as removed.
- A change of provider clears the saved model unless it names one; a model the environment gives stays.
- A server that listens beyond this machine takes no changes.
- The embedder Test reports whether the embedder answers. In the job program, a successful Test makes a failed job run again.
- The model list comes from the chosen server; a refusing server gets the plain "does not answer at" sentence.

Left unprotected: that `configure_embedder` receives the new settings, the other transport errors of `listing_problem`, both old and new variable set together, and the settings lock staying apart from the write lock during a long update.

## Gotchas

- Changing the provider without naming a model clears the saved model, since a model belongs to one provider. A model set by the environment stays.
- If the system cannot store secrets, saving one fails with a hint to use the environment variable.
- `settings_lock` is separate from the write lock, so a settings change never waits for a long update.
- A successful Test is the only retry for a failed embedding job, besides an update or a restart.

## See also

- [[_index]]
- [[cl-server]]
