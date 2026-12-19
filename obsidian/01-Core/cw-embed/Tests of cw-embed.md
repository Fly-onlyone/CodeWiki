---
tags: [core, cw-embed, test-suite]
---

# Tests of cw-embed

> Tests of the `cw-embed` crate in `crates/cw-embed/tests`: 1 file, 20 tests.

## What it protects

This suite guards the wire contract of the embedders: the requests they send to an embedding server and how they read its answers. It checks the path and body of each request, the bearer token (sent only when one is set), vectors normalised and put in order by index, and a refusal of a short answer. It also guards the model lists of Ollama and LM Studio, the probe that reports a vector length, error texts that name the status and the setting that holds a refused token, and the retry rules: a rate limit is never retried, while a batch refused as too long is cut and sent again, then text by text. The tests run real HTTP against a stand-in server, so they check the request shape, not the real service.

## Source

- `crates/cw-embed/tests/wire.rs` — test file

## How it works

Each test starts a small TCP server on a free local port in a thread. `serve_once` answers one request and `serve_many` answers a list of replies in order. Both hand back every request received (path, authorization header and JSON body), so a test can assert on what the embedder sent. The helper `inputs` picks the texts of each embeddings request out of those, which the retry tests compare. llama.cpp and mistral.rs read the model list before they embed, so their tests put a `listing` reply first. Settings for the model list come from a small closure in place of the real environment, using the `CODELORE_*` names. A test for a dead server binds a port and closes it. Run one test alone by adding its name to the command in `Tests`.

## Tests

- `crates/cw-embed/tests/wire.rs` — 20 tests: `ollama_lists_each_model_with_its_capabilities`, `an_ollama_model_whose_details_fail_is_still_listed`, `a_server_lists_with_its_token_and_path`, `providers_without_a_list_give_none`, `a_server_that_does_not_answer_is_an_error_naming_it`, `ollama_embedder_posts_a_batch_and_normalizes_vectors`, `openai_embedder_sends_a_bearer_token_and_orders_by_index`, `embedders_report_http_errors_and_short_responses`, `a_probe_embeds_one_word_and_reports_the_vector_length`, `a_failed_probe_carries_the_providers_explanation`, `each_local_server_gets_its_path_and_a_token_only_when_one_is_set`, `an_address_ending_in_v1_is_the_server_root`, `a_refused_token_says_which_setting_holds_it`, `a_rate_limit_is_not_retried_even_when_it_says_exceeded`, `a_batch_refused_as_too_long_is_sent_again_with_shorter_texts`, `a_status_500_about_length_is_retried`, `a_batch_refused_twice_is_sent_text_by_text`, `a_known_model_gets_its_prefixes_and_a_name_that_says_so`, `the_retry_for_a_too_long_batch_cuts_the_prefixed_text`, `a_server_that_does_not_list_the_model_is_not_asked_for_vectors`. Run: `cargo test -p cw-embed --test wire`.

## Protects

- [[Embedder]]
- [[List Module (cw-embed)]]
- [[LocalEmbedder]]
- [[Logs Module]]
- [[OllamaEmbedder]]
- [[OpenAiEmbedder]]
- [[Prefix Module]]
- [[Server]]

## Gotchas

- The fixtures follow each server's documentation. A real server that changes its answer shape would not fail these tests.
- Each stand-in thread serves an exact number of requests. If the embedder sends fewer or more than the test expects, the test hangs or fails on a join, not with a clear message.
- Some tests leak strings on purpose to get static settings; harmless, but do not copy it.
- The local embedder is run in the probe test, so that test depends on the local embedder being available.

## See also

- [[_index]]
- [[cw-embed]]
- [[Testing]]
