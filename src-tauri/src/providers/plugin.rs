use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::AppError;
use crate::providers::types::{OnlineTrack, ProviderAuthField, ProviderCapabilities};
use crate::providers::MusicProvider;
use crate::security::credentials::CredentialStore;
use crate::security::validation::validate_remote_url;

pub const PLUGIN_SCHEMA_VERSION: u32 = 1;
pub const MAX_PLUGIN_MANIFEST_BYTES: usize = 256 * 1024;
pub const RESERVED_BUILTIN_IDS: &[&str] = &[
    "local",
    "audius",
    "internet_archive",
    "radio_browser",
    "direct_url",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginBasicAuth {
    pub username_field: String,
    pub password_field: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginAuthTokenConfig {
    pub url: String,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub basic_auth: Option<PluginBasicAuth>,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub form_body: HashMap<String, String>,
    pub token_path: String,
    #[serde(default)]
    pub expires_in_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginTrackMapping {
    pub external_id: String,
    pub title: String,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub artist_fallback: Option<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub album_fallback: Option<String>,
    #[serde(default)]
    pub duration: Option<String>,
    #[serde(default)]
    pub duration_unit: Option<String>,
    #[serde(default)]
    pub stream_url: Vec<String>,
    #[serde(default)]
    pub stream_url_template: Option<String>,
    #[serde(default)]
    pub download_url: Option<String>,
    #[serde(default)]
    pub downloadable_path: Option<String>,
    #[serde(default)]
    pub artwork_url: Vec<String>,
    #[serde(default)]
    pub external_url_path: Option<String>,
    #[serde(default)]
    pub external_url_template: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginSearchConfig {
    pub url: String,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub default_query: Option<String>,
    #[serde(default)]
    pub max_limit: Option<usize>,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub query_params: HashMap<String, String>,
    pub items_path: String,
    pub mapping: PluginTrackMapping,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginResolveStreamConfig {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub direct_url_template: Option<String>,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub query_params: HashMap<String, String>,
    #[serde(default)]
    pub stream_url_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    #[serde(default)]
    pub homepage: Option<String>,
    pub tier: String,
    pub status_label: String,
    pub description: String,
    pub restriction_note: String,
    #[serde(default)]
    pub auth_help: Option<String>,
    #[serde(default)]
    pub default_enabled: bool,
    pub capabilities: ProviderCapabilities,
    #[serde(default)]
    pub auth_fields: Vec<ProviderAuthField>,
    #[serde(default)]
    pub auth_token: Option<PluginAuthTokenConfig>,
    #[serde(default)]
    pub search: Option<PluginSearchConfig>,
    #[serde(default)]
    pub resolve_stream: Option<PluginResolveStreamConfig>,
}

fn sanitize_template_url_for_validation(url_template: &str) -> String {
    let mut out = String::with_capacity(url_template.len());
    let mut rest = url_template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start + 2..].find("}}") {
            out.push_str("placeholder");
            rest = &rest[start + 2 + end + 2..];
        } else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

pub fn validate_plugin_manifest(manifest: &PluginManifest) -> Result<(), AppError> {
    if manifest.schema_version != PLUGIN_SCHEMA_VERSION {
        return Err(AppError::Config(format!(
            "Unsupported plugin schema_version {} (expected {})",
            manifest.schema_version, PLUGIN_SCHEMA_VERSION
        )));
    }

    let id = manifest.id.as_str();
    if id.len() < 2 || id.len() > 40 {
        return Err(AppError::Config(
            "Plugin id must be between 2 and 40 characters".to_string(),
        ));
    }
    let mut chars = id.chars();
    let first_ok = chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    let rest_ok =
        chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-');
    if !first_ok || !rest_ok {
        return Err(AppError::Config(
            "Plugin id must match ^[a-z0-9][a-z0-9_-]{1,39}$".to_string(),
        ));
    }
    if RESERVED_BUILTIN_IDS.contains(&id) {
        return Err(AppError::Config(format!(
            "Plugin id '{id}' cannot override a built-in provider"
        )));
    }

    if manifest.name.trim().is_empty()
        || manifest.version.trim().is_empty()
        || manifest.description.trim().is_empty()
    {
        return Err(AppError::Config(
            "Plugin name, version, and description are required".to_string(),
        ));
    }

    if let Some(auth_token) = &manifest.auth_token {
        let check_url = sanitize_template_url_for_validation(&auth_token.url);
        validate_remote_url(&check_url, false)?;
    }

    if manifest.capabilities.search {
        let search = manifest.search.as_ref().ok_or_else(|| {
            AppError::Config(
                "Plugin with search capability must define a 'search' section".to_string(),
            )
        })?;
        let check_url = sanitize_template_url_for_validation(&search.url);
        validate_remote_url(&check_url, false)?;
        if search.items_path.trim().is_empty()
            || search.mapping.external_id.trim().is_empty()
            || search.mapping.title.trim().is_empty()
        {
            return Err(AppError::Config(
                "Plugin search mapping requires items_path, external_id, and title".to_string(),
            ));
        }
    } else if let Some(search) = &manifest.search {
        let check_url = sanitize_template_url_for_validation(&search.url);
        validate_remote_url(&check_url, false)?;
    }

    if let Some(resolve) = &manifest.resolve_stream {
        if let Some(url) = &resolve.url {
            let check_url = sanitize_template_url_for_validation(url);
            validate_remote_url(&check_url, false)?;
        }
    }

    Ok(())
}

pub fn extract_value<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = root;
    for segment in path.split('.').filter(|s| !s.is_empty()) {
        if let Ok(index) = segment.parse::<usize>() {
            current = current.as_array()?.get(index)?;
        } else {
            current = current.as_object()?.get(segment)?;
        }
    }
    Some(current)
}

fn value_to_nonempty_string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

pub fn extract_string(root: &Value, path: &str) -> Option<String> {
    let segments: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    if segments.is_empty() {
        return None;
    }

    if let Some(arr_pos) = segments.iter().position(|s| s.ends_with("[]")) {
        let prefix = segments[..arr_pos].join(".");
        let array_key = segments[arr_pos].trim_end_matches("[]");
        let suffix = segments[arr_pos + 1..].join(".");

        let parent = if prefix.is_empty() {
            root
        } else {
            extract_value(root, &prefix)?
        };
        let array = parent.as_object()?.get(array_key)?.as_array()?;
        let parts: Vec<String> = array
            .iter()
            .filter_map(|item| {
                let target = if suffix.is_empty() {
                    item
                } else {
                    extract_value(item, &suffix)?
                };
                value_to_nonempty_string(target)
            })
            .collect();
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(", "))
        }
    } else {
        extract_value(root, path).and_then(value_to_nonempty_string)
    }
}

pub fn extract_duration_ms(root: &Value, path: &str, unit: Option<&str>) -> i64 {
    let Some(val) = extract_value(root, path) else {
        return 0;
    };
    let raw = match val {
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => s.trim().parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    };
    if raw <= 0.0 {
        return 0;
    }
    match unit {
        Some("seconds") => (raw * 1000.0).round() as i64,
        _ => raw.round() as i64,
    }
}

pub fn extract_bool(root: &Value, path: &str) -> bool {
    match extract_value(root, path) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_i64().unwrap_or(0) != 0,
        Some(Value::String(s)) => matches!(s.trim().to_ascii_lowercase().as_str(), "true" | "1"),
        _ => false,
    }
}

pub fn render_template(template: &str, vars: &HashMap<String, String>) -> String {
    let mut result = template.to_string();
    for (k, v) in vars {
        let token = format!("{{{{{k}}}}}");
        result = result.replace(&token, v);
    }
    result
}

pub struct PluginProvider {
    manifest: PluginManifest,
    token_cache: Mutex<Option<(String, Instant)>>,
}

impl PluginProvider {
    pub fn new(manifest: PluginManifest) -> Result<Self, AppError> {
        validate_plugin_manifest(&manifest)?;
        Ok(Self {
            manifest,
            token_cache: Mutex::new(None),
        })
    }

    pub fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    fn resolve_auth_vars(&self) -> Result<HashMap<String, String>, AppError> {
        let mut vars = HashMap::new();
        for field in &self.manifest.auth_fields {
            let val =
                CredentialStore::get_secret(&self.manifest.id, &field.key)?.ok_or_else(|| {
                    AppError::Provider(format!(
                        "Add your {} in Settings -> Providers to use {}.",
                        field.label, self.manifest.name
                    ))
                })?;
            vars.insert(field.key.clone(), val);
        }
        Ok(vars)
    }

    async fn ensure_access_token(
        &self,
        client: &reqwest::Client,
        vars: &mut HashMap<String, String>,
    ) -> Result<(), AppError> {
        let Some(token_cfg) = &self.manifest.auth_token else {
            return Ok(());
        };

        if let Ok(guard) = self.token_cache.lock() {
            if let Some((cached, expires_at)) = guard.as_ref() {
                if Instant::now() < *expires_at {
                    vars.insert("access_token".to_string(), cached.clone());
                    return Ok(());
                }
            }
        }

        let url = render_template(&token_cfg.url, vars);
        validate_remote_url(&url, false)?;

        let method = token_cfg
            .method
            .as_deref()
            .unwrap_or("POST")
            .to_ascii_uppercase();
        let mut req = if method == "GET" {
            client.get(&url)
        } else {
            client.post(&url)
        };

        if let Some(basic) = &token_cfg.basic_auth {
            let user = vars.get(&basic.username_field).cloned().unwrap_or_default();
            let pass = vars.get(&basic.password_field).cloned().unwrap_or_default();
            req = req.basic_auth(user, Some(pass));
        }

        for (k, v) in &token_cfg.headers {
            req = req.header(k, render_template(v, vars));
        }

        if !token_cfg.form_body.is_empty() {
            let form: Vec<(String, String)> = token_cfg
                .form_body
                .iter()
                .map(|(k, v)| (k.clone(), render_template(v, vars)))
                .collect();
            req = req.form(&form);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| AppError::Provider(format!("{} auth failed: {e}", self.manifest.name)))?;
        if !resp.status().is_success() {
            return Err(AppError::Provider(format!(
                "{} auth returned HTTP {}",
                self.manifest.name,
                resp.status()
            )));
        }

        let body: Value = resp
            .json()
            .await
            .map_err(|e| AppError::Provider(format!("{} auth JSON: {e}", self.manifest.name)))?;
        let token = extract_string(&body, &token_cfg.token_path).ok_or_else(|| {
            AppError::Provider(format!(
                "{} auth response missing token at '{}'",
                self.manifest.name, token_cfg.token_path
            ))
        })?;

        let ttl_secs = token_cfg
            .expires_in_path
            .as_deref()
            .and_then(|p| extract_value(&body, p))
            .and_then(|v| v.as_u64())
            .unwrap_or(3000)
            .saturating_sub(60)
            .max(30);

        if let Ok(mut guard) = self.token_cache.lock() {
            *guard = Some((
                token.clone(),
                Instant::now() + Duration::from_secs(ttl_secs),
            ));
        }
        vars.insert("access_token".to_string(), token);
        Ok(())
    }

    pub fn parse_search_response(&self, raw_json: &str) -> Result<Vec<OnlineTrack>, AppError> {
        let search_cfg = self.manifest.search.as_ref().ok_or_else(|| {
            AppError::UnsupportedProviderAction(format!(
                "'{}' does not support search",
                self.manifest.name
            ))
        })?;
        let parsed: Value = serde_json::from_str(raw_json)
            .map_err(|e| AppError::Provider(format!("{} JSON: {e}", self.manifest.name)))?;

        let items = extract_value(&parsed, &search_cfg.items_path)
            .and_then(|v| v.as_array())
            .ok_or_else(|| {
                AppError::Provider(format!(
                    "{} JSON missing array at '{}'",
                    self.manifest.name, search_cfg.items_path
                ))
            })?;

        let map = &search_cfg.mapping;
        let can_stream = self.manifest.capabilities.stream_playback;
        let can_download = self.manifest.capabilities.download;

        let tracks = items
            .iter()
            .filter_map(|item| {
                let external_id = extract_string(item, &map.external_id)?;
                let title = extract_string(item, &map.title)?;

                let artist = map
                    .artist
                    .as_deref()
                    .and_then(|p| extract_string(item, p))
                    .or_else(|| map.artist_fallback.clone())
                    .unwrap_or_else(|| self.manifest.name.clone());

                let album = map
                    .album
                    .as_deref()
                    .and_then(|p| extract_string(item, p))
                    .or_else(|| map.album_fallback.clone())
                    .unwrap_or_else(|| self.manifest.name.clone());

                let duration_ms = map
                    .duration
                    .as_deref()
                    .map(|p| extract_duration_ms(item, p, map.duration_unit.as_deref()))
                    .unwrap_or(0);

                let mut item_vars = HashMap::new();
                item_vars.insert("external_id".to_string(), external_id.clone());

                let stream_url = if can_stream {
                    map.stream_url
                        .iter()
                        .find_map(|p| extract_string(item, p))
                        .or_else(|| {
                            map.stream_url_template
                                .as_deref()
                                .map(|tpl| render_template(tpl, &item_vars))
                        })
                } else {
                    None
                };

                let downloadable = can_download
                    && map
                        .downloadable_path
                        .as_deref()
                        .map(|p| extract_bool(item, p))
                        .unwrap_or(true);

                let download_url = if downloadable {
                    map.download_url
                        .as_deref()
                        .and_then(|p| extract_string(item, p))
                } else {
                    None
                };

                let artwork_url = map.artwork_url.iter().find_map(|p| extract_string(item, p));

                let external_url = map
                    .external_url_path
                    .as_deref()
                    .and_then(|p| extract_string(item, p))
                    .or_else(|| {
                        map.external_url_template
                            .as_deref()
                            .map(|tpl| render_template(tpl, &item_vars))
                    });

                let license = map.license.as_deref().and_then(|p| extract_string(item, p));

                Some(OnlineTrack {
                    provider_id: self.manifest.id.clone(),
                    external_id,
                    title,
                    artist,
                    album,
                    duration_ms,
                    stream_url,
                    download_url,
                    artwork_url,
                    external_url,
                    license,
                    downloadable,
                })
            })
            .collect();

        Ok(tracks)
    }
}

#[async_trait]
impl MusicProvider for PluginProvider {
    fn id(&self) -> &str {
        &self.manifest.id
    }
    fn name(&self) -> &str {
        &self.manifest.name
    }
    fn tier(&self) -> &str {
        &self.manifest.tier
    }
    fn status_label(&self) -> &str {
        &self.manifest.status_label
    }
    fn description(&self) -> &str {
        &self.manifest.description
    }
    fn restriction_note(&self) -> &str {
        &self.manifest.restriction_note
    }
    fn auth_help(&self) -> Option<&str> {
        self.manifest.auth_help.as_deref()
    }
    fn default_enabled(&self) -> bool {
        self.manifest.default_enabled
    }
    fn implemented_for_streaming(&self) -> bool {
        self.manifest.capabilities.stream_playback
    }
    fn capabilities(&self) -> ProviderCapabilities {
        self.manifest.capabilities.clone()
    }
    fn auth_fields(&self) -> Vec<ProviderAuthField> {
        self.manifest.auth_fields.clone()
    }
    fn is_plugin(&self) -> bool {
        true
    }
    fn plugin_version(&self) -> Option<&str> {
        Some(&self.manifest.version)
    }
    fn plugin_author(&self) -> Option<&str> {
        Some(&self.manifest.author)
    }

    async fn search(&self, query: &str, limit: usize) -> Result<Vec<OnlineTrack>, AppError> {
        let search_cfg = self.manifest.search.as_ref().ok_or_else(|| {
            AppError::UnsupportedProviderAction(format!(
                "'{}' does not support search",
                self.manifest.name
            ))
        })?;

        let mut vars = self.resolve_auth_vars()?;
        let effective_limit = match search_cfg.max_limit {
            Some(max_l) => limit.min(max_l).max(1),
            None => limit.max(1),
        };
        let q = if query.trim().is_empty() {
            search_cfg.default_query.as_deref().unwrap_or("synthwave")
        } else {
            query.trim()
        };
        vars.insert("query".to_string(), q.to_string());
        vars.insert("limit".to_string(), effective_limit.to_string());

        let client = reqwest::Client::builder()
            .user_agent("Auraliq/1.1.0 (https://github.com/JustyPixels/auraliq)")
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| AppError::Provider(e.to_string()))?;

        self.ensure_access_token(&client, &mut vars).await?;

        let url = render_template(&search_cfg.url, &vars);
        validate_remote_url(&url, false)?;

        let method = search_cfg
            .method
            .as_deref()
            .unwrap_or("GET")
            .to_ascii_uppercase();
        let mut req = if method == "POST" {
            client.post(&url)
        } else {
            client.get(&url)
        };

        for (k, v) in &search_cfg.headers {
            req = req.header(k, render_template(v, &vars));
        }

        if !search_cfg.query_params.is_empty() {
            let params: Vec<(String, String)> = search_cfg
                .query_params
                .iter()
                .map(|(k, v)| (k.clone(), render_template(v, &vars)))
                .collect();
            req = req.query(&params);
        }

        let resp = req.send().await.map_err(|e| {
            AppError::Provider(format!("{} request failed: {e}", self.manifest.name))
        })?;

        if !resp.status().is_success() {
            return Err(AppError::Provider(format!(
                "{} returned HTTP {}",
                self.manifest.name,
                resp.status()
            )));
        }

        let body = resp
            .text()
            .await
            .map_err(|e| AppError::Provider(e.to_string()))?;
        self.parse_search_response(&body)
    }

    async fn resolve_stream(&self, external_id: &str) -> Result<String, AppError> {
        if !self.manifest.capabilities.stream_playback {
            return Err(AppError::UnsupportedProviderAction(format!(
                "'{}' does not permit direct in-app audio streaming",
                self.manifest.name
            )));
        }
        let resolve_cfg = self.manifest.resolve_stream.as_ref().ok_or_else(|| {
            AppError::UnsupportedProviderAction(format!(
                "'{}' has no stream resolution endpoint",
                self.manifest.name
            ))
        })?;

        let mut vars = self.resolve_auth_vars()?;
        vars.insert("external_id".to_string(), external_id.to_string());

        if let Some(tpl) = &resolve_cfg.direct_url_template {
            let direct = render_template(tpl, &vars);
            validate_remote_url(&direct, true)?;
            return Ok(direct);
        }

        let raw_url = resolve_cfg.url.as_deref().ok_or_else(|| {
            AppError::Provider(format!(
                "{} resolve_stream missing url or direct_url_template",
                self.manifest.name
            ))
        })?;

        let client = reqwest::Client::builder()
            .user_agent("Auraliq/1.1.0 (https://github.com/JustyPixels/auraliq)")
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| AppError::Provider(e.to_string()))?;

        self.ensure_access_token(&client, &mut vars).await?;

        let url = render_template(raw_url, &vars);
        validate_remote_url(&url, false)?;

        let mut req = client.get(&url);
        for (k, v) in &resolve_cfg.headers {
            req = req.header(k, render_template(v, &vars));
        }
        if !resolve_cfg.query_params.is_empty() {
            let params: Vec<(String, String)> = resolve_cfg
                .query_params
                .iter()
                .map(|(k, v)| (k.clone(), render_template(v, &vars)))
                .collect();
            req = req.query(&params);
        }

        let resp = req.send().await.map_err(|e| {
            AppError::Provider(format!("{} resolve failed: {e}", self.manifest.name))
        })?;
        if !resp.status().is_success() {
            return Err(AppError::Provider(format!(
                "{} returned HTTP {}",
                self.manifest.name,
                resp.status()
            )));
        }
        let body: Value = resp
            .json()
            .await
            .map_err(|e| AppError::Provider(e.to_string()))?;
        let path = resolve_cfg
            .stream_url_path
            .as_deref()
            .unwrap_or("stream_url");
        let resolved = extract_string(&body, path).ok_or_else(|| {
            AppError::Provider(format!(
                "{} stream response missing '{}'",
                self.manifest.name, path
            ))
        })?;
        validate_remote_url(&resolved, true)?;
        Ok(resolved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_parses_official_jamendo_plugin_manifest() {
        let raw = include_str!("../../../plugins/jamendo.auraliq-plugin.json");
        let manifest: PluginManifest = serde_json::from_str(raw).unwrap();
        let plugin = PluginProvider::new(manifest).unwrap();

        let fixture = r#"{
            "results": [{
                "id": "19283",
                "name": "Retro Tape",
                "duration": 180,
                "artist_name": "Tape Artist",
                "album_name": "Cassette 94",
                "album_image": "https://img.jamendo.com/cover.jpg",
                "audio": "https://mp3d.jamendo.com/stream.mp3",
                "audiodownload": "https://mp3d.jamendo.com/dl.mp3",
                "audiodownload_allowed": true,
                "license_ccurl": "https://creativecommons.org/licenses/by/4.0/",
                "shareurl": "https://jamendo.com/track/19283"
            }]
        }"#;

        let tracks = plugin.parse_search_response(fixture).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].provider_id, "jamendo");
        assert_eq!(tracks[0].duration_ms, 180_000);
        assert!(tracks[0].downloadable);
        assert_eq!(
            tracks[0].download_url.as_deref(),
            Some("https://mp3d.jamendo.com/dl.mp3")
        );
    }

    #[test]
    fn validates_and_parses_official_freesound_plugin_manifest() {
        let raw = include_str!("../../../plugins/freesound.auraliq-plugin.json");
        let manifest: PluginManifest = serde_json::from_str(raw).unwrap();
        let plugin = PluginProvider::new(manifest).unwrap();

        let fixture = r#"{
            "results": [{
                "id": 777,
                "name": "Analog Pad",
                "username": "synthlab",
                "duration": 42.5,
                "previews": { "preview-hq-mp3": "https://cdn.freesound.org/777-hq.mp3" },
                "license": "https://creativecommons.org/publicdomain/zero/1.0/",
                "url": "https://freesound.org/s/777/"
            }]
        }"#;

        let tracks = plugin.parse_search_response(fixture).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].external_id, "777");
        assert_eq!(tracks[0].duration_ms, 42_500);
        assert_eq!(
            tracks[0].stream_url.as_deref(),
            Some("https://cdn.freesound.org/777-hq.mp3")
        );
        assert!(!tracks[0].downloadable);
    }

    #[test]
    fn validates_and_parses_official_youtube_plugin_manifest() {
        let raw = include_str!("../../../plugins/youtube.auraliq-plugin.json");
        let manifest: PluginManifest = serde_json::from_str(raw).unwrap();
        let plugin = PluginProvider::new(manifest).unwrap();

        let fixture = r#"{
            "items": [{
                "id": { "videoId": "dQw4w9WgXcQ" },
                "snippet": {
                    "title": "Demo Track",
                    "channelTitle": "Official Channel",
                    "thumbnails": { "medium": { "url": "https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg" } }
                }
            }]
        }"#;

        let tracks = plugin.parse_search_response(fixture).unwrap();
        assert_eq!(tracks.len(), 1);
        assert!(tracks[0].stream_url.is_none());
        assert!(!tracks[0].downloadable);
        assert_eq!(
            tracks[0].external_url.as_deref(),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
        );
    }

    #[test]
    fn validates_and_parses_official_spotify_plugin_manifest() {
        let raw = include_str!("../../../plugins/spotify.auraliq-plugin.json");
        let manifest: PluginManifest = serde_json::from_str(raw).unwrap();
        let plugin = PluginProvider::new(manifest).unwrap();

        let fixture = r#"{
            "tracks": {
                "items": [{
                    "id": "4uLU6hMCjMI75M1A2tKUQC",
                    "name": "Midnight City",
                    "duration_ms": 243000,
                    "artists": [{ "name": "M83" }, { "name": "Guest" }],
                    "album": {
                        "name": "Hurry Up, We're Dreaming",
                        "images": [{ "url": "https://i.scdn.co/image/cover.jpg" }]
                    },
                    "external_urls": { "spotify": "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC" }
                }]
            }
        }"#;

        let tracks = plugin.parse_search_response(fixture).unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].artist, "M83, Guest");
        assert_eq!(tracks[0].album, "Hurry Up, We're Dreaming");
        assert_eq!(tracks[0].duration_ms, 243_000);
        assert!(tracks[0].stream_url.is_none());
        assert!(!tracks[0].downloadable);
        assert_eq!(
            tracks[0].external_url.as_deref(),
            Some("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC")
        );
    }

    #[test]
    fn rejects_invalid_or_ssrf_plugin_manifests() {
        let base: PluginManifest =
            serde_json::from_str(include_str!("../../../plugins/jamendo.auraliq-plugin.json"))
                .unwrap();

        let mut bad_schema = base.clone();
        bad_schema.schema_version = 99;
        assert!(validate_plugin_manifest(&bad_schema).is_err());

        let mut shadowed_builtin = base.clone();
        shadowed_builtin.id = "audius".to_string();
        assert!(validate_plugin_manifest(&shadowed_builtin).is_err());

        let mut bad_id = base.clone();
        bad_id.id = "Bad ID!".to_string();
        assert!(validate_plugin_manifest(&bad_id).is_err());

        let mut http_url = base.clone();
        http_url.search.as_mut().unwrap().url = "http://api.jamendo.com/v3.0/tracks/".to_string();
        assert!(validate_plugin_manifest(&http_url).is_err());

        let mut ssrf_url = base;
        ssrf_url.search.as_mut().unwrap().url = "https://127.0.0.1/tracks".to_string();
        assert!(validate_plugin_manifest(&ssrf_url).is_err());
    }
}
