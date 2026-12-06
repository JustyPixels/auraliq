# Auraliq Provider Plugins

Auraliq Base ships **only** with free, zero-account music sources (`Local Library`, `Audius`, `Internet Archive`, `Radio Browser`, and `Direct Audio URLs & RSS`).

All API-key or restricted platforms live here as **independent, optional `.auraliq-plugin.json` manifests** powered by the **Auraliq Provider Plugin SDK (`v1`)**:

- [`jamendo.auraliq-plugin.json`](./jamendo.auraliq-plugin.json) — Jamendo Creative Commons catalog (BYOK `client_id`)
- [`freesound.auraliq-plugin.json`](./freesound.auraliq-plugin.json) — Freesound CC audio & stems (BYOK `api_key`)
- [`youtube.auraliq-plugin.json`](./youtube.auraliq-plugin.json) — YouTube Data API v3 search with external watch handoff (`api_key`)
- [`spotify.auraliq-plugin.json`](./spotify.auraliq-plugin.json) — Spotify Web API metadata search with OAuth2 Client Credentials & external handoff (`client_id` + `client_secret`)

## Installing a Plugin

1. Open **Auraliq → Settings → Providers**.
2. Click **Install Plugin (.json)** and select any `.auraliq-plugin.json` file (or paste its raw HTTPS URL in **Install from HTTPS URL**).
3. Enter your own API credentials if the plugin requires authentication (stored encrypted in Windows Credential Manager).
4. Search for tracks from the newly added source chip on the **Search** page!

See [`docs/PLUGIN_SDK.md`](../docs/PLUGIN_SDK.md) for the full manifest specification.
