# Local translation: upstream components and corresponding source

Deskway's integration is independent of the browser's online translation
services. The upstream Bergamot engine, Emscripten loader and translation
models are provided under **Mozilla Public License 2.0**; see [LICENSE](LICENSE).
Deskway's own integration remains under its existing license.

* [Bergamot Translator source and license](https://github.com/browsermt/bergamot-translator).
* [Mozilla Translations source and license](https://github.com/mozilla/translations),
  including inference/build instructions and model training pipeline.
  The model-file licensing is explicitly stated in the repository README
  ([clarification](https://github.com/mozilla/translations/pull/1454)).
* Engine WASM: Mozilla Translations v0.6.0, engine format 4.0,
  [corresponding source revision](https://github.com/mozilla/translations/tree/1de4a085d3a7afb625c51a60aabb5ad298e4059f).
  See `inference/scripts/build-wasm.py` and the upstream dependency sources
  and licensing notices (including Bergamot/Marian and their dependencies).
  The [Mozilla Remote Settings engine record](https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-wasm-v2/records)
  identifies the release.
  [Original WASM attachment](https://firefox-settings-attachments.cdn.mozilla.net/main-workspace/translations-wasm-v2/a76f9efe-b185-4a7f-9c3b-5f5d216d12e6.zst)
  (SHA-256: `327fcfc7b7e9d95f6fa0844ebf899cfc05469872ef02d3aef5783182839a6255`).
  Deskway decompresses the original Zstandard artifact and recompresses the
  identical bytes with `gzip -n -9` for Chromium's DecompressionStream.
  Uncompressed SHA-256: `f38ef807636a7c994afedaab7ff8ffe0d590d21897f05139f747b80fd7bbe926`.
* Unmodified Firefox JavaScript loader from
  [Firefox revision 48d55cf7](https://github.com/mozilla-firefox/firefox/blob/48d55cf7ec80093903e2ef7f58b61a84a22ef716/toolkit/components/translations/bergamot-translator/bergamot-translator.js),
  generated from [Mozilla Translations revision eea6e5a8](https://github.com/mozilla/translations/tree/eea6e5a80aa4ddd86d9cc35ce9a65b79aa3ab96d).
  The loader and WASM have been exercised together in Chromium.
  Loader SHA-256: `faff1ef6285b0d26f01787776fd49299dfb756ecb9688aa990c250e66797b47d`.

## Models

No model weights are included in the executable. `catalog.json` pins
released desktop model families (format 3.x), per-file published uncompressed
SHA-256 and sizes. Sources:
[Mozilla production model catalog](https://storage.googleapis.com/moz-fx-translations-data--303e-prod-translations-data/db/models.json)
and [Mozilla Remote Settings model records](https://firefox.settings.services.mozilla.com/v1/buckets/main/collections/translations-models-v2/records).
The catalog's gzip object lengths are from the official Mozilla storage
objects (the same uncompressed files, checked before use).
English → Vietnamese needs 26,890,915 bytes of downloads; other supported
languages pivot through English. Do not silently update the catalog or
accept a different hash. Model artifacts are fetched only after consent
(or reused from the profile); no text is included in those requests.

A worker is created only for pending text batches, inside a hidden 1×1
off-screen browser with its own fresh in-memory CEF RequestContext. CEF
does not share renderers between different RequestContexts. The browser
can only load the two pinned local host resources and a local Blob worker;
it has no generic sidebar commands. When the page has no further text,
or on cancellation, failure or shutdown, Deskway closes the entire hidden
browser and drops the context instead of just terminating a worker in the
long-lived sidebar renderer. DOM additions after idle start a new context.
Only the compressed model files on disk and restoration data for the
translated DOM remain. The engine never sends page text to a translation
server. Model downloads are explicitly approved through the existing
Deskway cards. Models are cached in the profile even for private-space
translation (model files are not browsing history or personal page text).

The language is selected from the document/selection's declared HTML language;
untagged documents default to English. Translation is limited to the main
document and normal text nodes, not editable fields, iframes or closed
shadow roots. One page translation session can actively process at a time.

## Optional real-engine Chromium test

Download the gzip files for `en-vi` and `es-en` from the pinned catalog
into a separate fixture directory (the test checks the decoded hashes).
With Python Playwright, psutil and Chromium headless shell installed:
`python3 assets/translate/tests/run.py /path/to/chrome-headless-shell /path/to/fixture`.
The fixture serves only local files and simulates the Rust IPC, streaming
chunks from disk and using a separate ephemeral Chromium context per
translation burst. Production page, worker, host HTML/JS and consent card
are exercised without a translation service. The test checks renderer
PIDs disappear after context close and records total Chromium process
tree RSS/PSS before, during and after (Linux; not native CEF/Windows).
No extra project runtime dependencies are required.
