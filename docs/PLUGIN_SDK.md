# Auraliq Provider Plugin SDK (`v1`)

Auraliq uses a **Spotube-v5-inspired modular provider architecture**:
- **Core App (`Auraliq Base`)** only bundles free, zero-account providers (`local`, `audius`, `internet_archive`, `radio_browser`, `direct_url`).
- **External / API-Key / Restricted Platforms** (`jamendo`, `freesound`, `youtube`, `spotify`, or community sources) run as standalone declarative `.auraliq-plugin.json` manifests stored in Auraliq's `plugins/` data directory.

## Security & Sandboxing Guarantees

- **Zero arbitrary code execution:** Plugins are declarative JSON manifests validated against [`plugins/auraliq-plugin.schema.json`](../plugins/auraliq-plugin.schema.json).
- **HTTPS + SSRF protection:** All `auth_token.url`, `search.url`, and `resolve_stream.url` endpoints must use `https://` and pass Auraliq's private-IP / localhost SSRF blocklist.
- **Strict capability enforcement:**
  - If `capabilities.stream_playback` is `false`, `stream_url` is stripped and in-app playback is blocked.
  - If `capabilities.download` is `false`, `downloadable` is forced to `false` and `download_url` is stripped.
- **Isolated credential storage:** `auth_fields` secrets are saved in Windows Credential Manager under `(plugin_id, field.key)` and automatically deleted when the plugin is uninstalled.
- **256 KB manifest size limit** and reserved built-in ID protection.

## Template Variables

Inside `headers`, `query_params`, `form_body`, and `url` fields:
- `{{query}}` — Search query (falls back to `search.default_query` when empty)
- `{{limit}}` — Result count limit (clamped to `search.max_limit` if set)
- `{{external_id}}` — Track ID during `resolve_stream` or `external_url_template`
- `{{access_token}}` — Cached OAuth2 token populated by `auth_token`
- `{{<field.key>}}` — Any secret configured in `auth_fields`

## JSON Path Syntax

- Dot notation: `"snippet.title"`, `"id.videoId"`
- Numeric array index: `"album.images.0.url"`
- Array field join: `"artists[].name"` (joins all non-empty items with `", "`)
