pub mod audius;
pub mod internet_archive;
pub mod plugin;
pub mod radio_browser;
pub mod types;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use async_trait::async_trait;

use crate::database::Database;
use crate::error::AppError;
use crate::security::credentials::CredentialStore;
use crate::security::validation::validate_remote_url;
use audius::AudiusProvider;
use internet_archive::InternetArchiveProvider;
use plugin::{PluginManifest, PluginProvider, MAX_PLUGIN_MANIFEST_BYTES, RESERVED_BUILTIN_IDS};
use radio_browser::RadioBrowserProvider;
pub use types::{
    OnlineTrack, ProviderAuthField, ProviderCapabilities, ProviderInfo, ProviderSearchResult,
};

#[async_trait]
pub trait MusicProvider: Send + Sync {
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn tier(&self) -> &str;
    fn status_label(&self) -> &str;
    fn description(&self) -> &str;
    fn restriction_note(&self) -> &str;
    fn auth_help(&self) -> Option<&str>;
    fn default_enabled(&self) -> bool;
    fn implemented_for_streaming(&self) -> bool;
    fn capabilities(&self) -> ProviderCapabilities;
    fn auth_fields(&self) -> Vec<ProviderAuthField>;
    fn is_plugin(&self) -> bool {
        false
    }
    fn plugin_version(&self) -> Option<&str> {
        None
    }
    fn plugin_author(&self) -> Option<&str> {
        None
    }

    async fn search(&self, _query: &str, _limit: usize) -> Result<Vec<OnlineTrack>, AppError> {
        Err(AppError::UnsupportedProviderAction(format!(
            "Online search is not supported by '{}'",
            self.name()
        )))
    }

    async fn resolve_stream(&self, _external_id: &str) -> Result<String, AppError> {
        Err(AppError::UnsupportedProviderAction(format!(
            "Stream resolution is not supported by '{}'",
            self.name()
        )))
    }
}

struct DescriptorProvider {
    id: &'static str,
    name: &'static str,
    tier: &'static str,
    status_label: &'static str,
    description: &'static str,
    restriction_note: &'static str,
    auth_help: Option<&'static str>,
    default_enabled: bool,
    implemented_for_streaming: bool,
    capabilities: ProviderCapabilities,
    auth_fields: Vec<(&'static str, &'static str, bool)>,
}

#[async_trait]
impl MusicProvider for DescriptorProvider {
    fn id(&self) -> &str {
        self.id
    }
    fn name(&self) -> &str {
        self.name
    }
    fn tier(&self) -> &str {
        self.tier
    }
    fn status_label(&self) -> &str {
        self.status_label
    }
    fn description(&self) -> &str {
        self.description
    }
    fn restriction_note(&self) -> &str {
        self.restriction_note
    }
    fn auth_help(&self) -> Option<&str> {
        self.auth_help
    }
    fn default_enabled(&self) -> bool {
        self.default_enabled
    }
    fn implemented_for_streaming(&self) -> bool {
        self.implemented_for_streaming
    }
    fn capabilities(&self) -> ProviderCapabilities {
        self.capabilities.clone()
    }
    fn auth_fields(&self) -> Vec<ProviderAuthField> {
        self.auth_fields
            .iter()
            .map(|(k, l, s)| ProviderAuthField {
                key: (*k).to_string(),
                label: (*l).to_string(),
                is_secret: *s,
            })
            .collect()
    }
}

fn builtin_free_providers() -> Vec<Arc<dyn MusicProvider>> {
    vec![
        Arc::new(DescriptorProvider {
            id: "local",
            name: "Local Library",
            tier: "Tier 1 — MVP Core",
            status_label: "Active (M4)",
            description: "Offline local music folders with Symphonia decoding and SQLite FTS5.",
            restriction_note: "WMA is unsupported by Symphonia; all data stays local.",
            auth_help: None,
            default_enabled: true,
            implemented_for_streaming: true,
            capabilities: ProviderCapabilities {
                search: true,
                metadata: true,
                stream_playback: true,
                external_playback_only: false,
                playback_control: true,
                playlists: true,
                download: false,
                offline_cache_allowed: false,
                lyrics: false,
                requires_auth: false,
            },
            auth_fields: vec![],
        }),
        Arc::new(AudiusProvider),
        Arc::new(InternetArchiveProvider),
        Arc::new(RadioBrowserProvider),
        Arc::new(DescriptorProvider {
            id: "direct_url",
            name: "Direct Audio URLs & RSS",
            tier: "Tier 2 — MVP Online",
            status_label: "Live (Stream URL)",
            description: "User-supplied HTTPS audio stream links and direct MP3/OGG/FLAC URLs.",
            restriction_note: "URLs are validated against SSRF and private-IP blocklists.",
            auth_help: None,
            default_enabled: true,
            implemented_for_streaming: true,
            capabilities: ProviderCapabilities {
                search: false,
                metadata: true,
                stream_playback: true,
                external_playback_only: false,
                playback_control: true,
                playlists: false,
                download: false,
                offline_cache_allowed: false,
                lyrics: false,
                requires_auth: false,
            },
            auth_fields: vec![],
        }),
    ]
}

fn load_plugins_from_dir(dir: &Path) -> Result<Vec<Arc<dyn MusicProvider>>, AppError> {
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut loaded: Vec<(String, Arc<dyn MusicProvider>)> = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_json = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("json"));
        if !is_json {
            continue;
        }
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if meta.len() as usize > MAX_PLUGIN_MANIFEST_BYTES {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<PluginManifest>(&raw) else {
            continue;
        };
        let Ok(provider) = PluginProvider::new(manifest) else {
            continue;
        };
        let id = provider.id().to_string();
        if loaded.iter().any(|(existing, _)| existing == &id) {
            continue;
        }
        loaded.push((id, Arc::new(provider)));
    }
    loaded.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(loaded.into_iter().map(|(_, p)| p).collect())
}

pub struct ProviderRegistry {
    builtins: Vec<Arc<dyn MusicProvider>>,
    plugins: RwLock<Vec<Arc<dyn MusicProvider>>>,
    plugins_dir: Option<PathBuf>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            builtins: builtin_free_providers(),
            plugins: RwLock::new(Vec::new()),
            plugins_dir: None,
        }
    }

    pub fn with_plugins_dir(dir: PathBuf) -> Result<Self, AppError> {
        fs::create_dir_all(&dir)?;
        let loaded = load_plugins_from_dir(&dir)?;
        Ok(Self {
            builtins: builtin_free_providers(),
            plugins: RwLock::new(loaded),
            plugins_dir: Some(dir),
        })
    }

    pub fn plugins_dir(&self) -> Option<&Path> {
        self.plugins_dir.as_deref()
    }

    pub fn is_builtin(&self, provider_id: &str) -> bool {
        RESERVED_BUILTIN_IDS.contains(&provider_id)
    }

    pub fn get(&self, provider_id: &str) -> Option<Arc<dyn MusicProvider>> {
        if let Some(found) = self.builtins.iter().find(|p| p.id() == provider_id) {
            return Some(Arc::clone(found));
        }
        let guard = self.plugins.read().ok()?;
        guard.iter().find(|p| p.id() == provider_id).map(Arc::clone)
    }

    pub fn list_providers(&self, db: &Database) -> Vec<ProviderInfo> {
        let mut all: Vec<Arc<dyn MusicProvider>> = self.builtins.clone();
        if let Ok(guard) = self.plugins.read() {
            all.extend(guard.iter().cloned());
        }

        all.into_iter()
            .map(|p| {
                let enabled = db
                    .is_provider_enabled(p.id(), p.default_enabled())
                    .unwrap_or(p.default_enabled());
                let fields = p.auth_fields();
                let auth_configured = if fields.is_empty() {
                    true
                } else {
                    fields
                        .iter()
                        .all(|f| CredentialStore::has_secret(p.id(), &f.key))
                };

                ProviderInfo {
                    id: p.id().to_string(),
                    name: p.name().to_string(),
                    tier: p.tier().to_string(),
                    status_label: p.status_label().to_string(),
                    description: p.description().to_string(),
                    restriction_note: p.restriction_note().to_string(),
                    enabled,
                    implemented_for_streaming: p.implemented_for_streaming(),
                    auth_configured,
                    auth_help: p.auth_help().map(ToString::to_string),
                    capabilities: p.capabilities(),
                    auth_fields: fields,
                    is_plugin: p.is_plugin(),
                    plugin_version: p.plugin_version().map(ToString::to_string),
                    plugin_author: p.plugin_author().map(ToString::to_string),
                }
            })
            .collect()
    }

    pub fn reload_plugins(&self) -> Result<usize, AppError> {
        let Some(dir) = &self.plugins_dir else {
            return Ok(0);
        };
        let loaded = load_plugins_from_dir(dir)?;
        let count = loaded.len();
        let mut guard = self
            .plugins
            .write()
            .map_err(|_| AppError::Internal("Plugin registry lock poisoned".to_string()))?;
        *guard = loaded;
        Ok(count)
    }

    pub fn install_plugin_from_json(&self, raw_json: &str) -> Result<PluginManifest, AppError> {
        if raw_json.len() > MAX_PLUGIN_MANIFEST_BYTES {
            return Err(AppError::Config(
                "Plugin manifest exceeds 256 KB limit".to_string(),
            ));
        }
        let manifest: PluginManifest = serde_json::from_str(raw_json)
            .map_err(|e| AppError::Config(format!("Invalid plugin manifest JSON: {e}")))?;
        let provider = PluginProvider::new(manifest.clone())?;

        let Some(dir) = &self.plugins_dir else {
            return Err(AppError::Internal(
                "Plugins directory is not configured".to_string(),
            ));
        };
        fs::create_dir_all(dir)?;
        let target = dir.join(format!("{}.auraliq-plugin.json", manifest.id));
        let legacy = dir.join(format!("{}.json", manifest.id));
        if legacy.exists() && legacy != target {
            let _ = fs::remove_file(&legacy);
        }
        let pretty = serde_json::to_string_pretty(&manifest)
            .map_err(|e| AppError::Internal(e.to_string()))?;
        fs::write(&target, pretty)?;
        drop(provider);
        self.reload_plugins()?;
        Ok(manifest)
    }

    pub fn install_plugin_from_file(&self, path: &Path) -> Result<PluginManifest, AppError> {
        let meta = fs::metadata(path)?;
        if meta.len() as usize > MAX_PLUGIN_MANIFEST_BYTES {
            return Err(AppError::Config(
                "Plugin manifest file exceeds 256 KB limit".to_string(),
            ));
        }
        let raw = fs::read_to_string(path)?;
        self.install_plugin_from_json(&raw)
    }

    pub async fn install_plugin_from_url(&self, raw_url: &str) -> Result<PluginManifest, AppError> {
        let validated = validate_remote_url(raw_url, false)?;
        let client = reqwest::Client::builder()
            .user_agent("Auraliq/1.1.0 (https://github.com/JustyPixels/auraliq)")
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| AppError::Provider(e.to_string()))?;

        let resp = client
            .get(validated)
            .send()
            .await
            .map_err(|e| AppError::Provider(format!("Plugin fetch failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Provider(format!(
                "Plugin URL returned HTTP {}",
                resp.status()
            )));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| AppError::Provider(e.to_string()))?;
        if bytes.len() > MAX_PLUGIN_MANIFEST_BYTES {
            return Err(AppError::Config(
                "Remote plugin manifest exceeds 256 KB limit".to_string(),
            ));
        }
        let raw = std::str::from_utf8(&bytes)
            .map_err(|_| AppError::Config("Plugin manifest must be valid UTF-8".to_string()))?;
        self.install_plugin_from_json(raw)
    }

    pub fn uninstall_plugin(&self, provider_id: &str) -> Result<(), AppError> {
        if self.is_builtin(provider_id) {
            return Err(AppError::Config(format!(
                "Built-in provider '{provider_id}' cannot be uninstalled"
            )));
        }
        let existing = self
            .get(provider_id)
            .ok_or_else(|| AppError::NotFound(format!("plugin {provider_id}")))?;
        for field in existing.auth_fields() {
            let _ = CredentialStore::delete_secret(provider_id, &field.key);
        }

        if let Some(dir) = &self.plugins_dir {
            for candidate in [
                dir.join(format!("{provider_id}.auraliq-plugin.json")),
                dir.join(format!("{provider_id}.json")),
            ] {
                if candidate.exists() {
                    fs::remove_file(candidate)?;
                }
            }
        }
        self.reload_plugins()?;
        Ok(())
    }

    pub async fn search(
        &self,
        provider_id: &str,
        enabled: bool,
        query: &str,
        limit: usize,
    ) -> Result<ProviderSearchResult, AppError> {
        let provider = self
            .get(provider_id)
            .ok_or_else(|| AppError::NotFound(format!("provider {provider_id}")))?;
        if !enabled {
            return Err(AppError::Provider(format!(
                "Provider '{}' is disabled. Enable it in Settings -> Providers.",
                provider.name()
            )));
        }
        if !provider.capabilities().search {
            return Err(AppError::UnsupportedProviderAction(format!(
                "'{}' does not support search",
                provider.name()
            )));
        }
        let tracks = provider.search(query, limit).await?;
        Ok(ProviderSearchResult {
            provider_id: provider_id.to_string(),
            tracks,
        })
    }

    pub async fn resolve_stream(
        &self,
        provider_id: &str,
        external_id: &str,
    ) -> Result<String, AppError> {
        let provider = self
            .get(provider_id)
            .ok_or_else(|| AppError::NotFound(format!("provider {provider_id}")))?;
        if !provider.capabilities().stream_playback {
            return Err(AppError::UnsupportedProviderAction(format!(
                "'{}' does not permit direct in-app audio streaming",
                provider.name()
            )));
        }
        provider.resolve_stream(external_id).await
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn base_registry_contains_only_free_zero_account_providers() {
        let registry = ProviderRegistry::new();
        for free_id in [
            "local",
            "audius",
            "internet_archive",
            "radio_browser",
            "direct_url",
        ] {
            let p = registry.get(free_id).expect("free provider present");
            assert!(!p.capabilities().requires_auth);
            assert!(!p.is_plugin());
        }

        for api_id in ["youtube", "spotify", "jamendo", "freesound"] {
            assert!(
                registry.get(api_id).is_none(),
                "'{api_id}' should be an external plugin, not built-in"
            );
        }

        let rb = registry.get("radio_browser").expect("radio browser");
        assert!(!rb.capabilities().download);
        assert!(!rb.capabilities().offline_cache_allowed);
        assert!(rb.implemented_for_streaming());
    }

    #[test]
    fn installs_reloads_and_uninstalls_external_plugins() {
        let dir = tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let registry = ProviderRegistry::with_plugins_dir(dir.path().to_path_buf()).unwrap();
        assert!(registry.get("youtube").is_none());

        let yt_json = include_str!("../../../plugins/youtube.auraliq-plugin.json");
        let installed = registry.install_plugin_from_json(yt_json).unwrap();
        assert_eq!(installed.id, "youtube");

        let list = registry.list_providers(&db);
        let yt = list.iter().find(|p| p.id == "youtube").expect("yt plugin");
        assert!(yt.is_plugin);
        assert!(!yt.capabilities.download);
        assert!(!yt.capabilities.offline_cache_allowed);
        assert!(yt.capabilities.external_playback_only);

        assert!(registry.uninstall_plugin("audius").is_err());
        registry.uninstall_plugin("youtube").unwrap();
        assert!(registry.get("youtube").is_none());
    }
}
