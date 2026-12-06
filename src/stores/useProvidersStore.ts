import { create } from "zustand";
import { backendApi, formatBackendError, isTauriRuntime, pickPluginFile } from "../api/backend";
import type { ProviderInfo } from "../types/providers";

export const DEFAULT_PROVIDERS: readonly ProviderInfo[] = [
  {
    id: "local",
    name: "Local Library",
    tier: "Tier 1 — MVP Core",
    status_label: "Active (M4)",
    description: "Offline local music folders with Symphonia decoding and SQLite FTS5.",
    restriction_note: "WMA is unsupported by Symphonia; all data stays local.",
    enabled: true,
    implemented_for_streaming: true,
    auth_configured: true,
    auth_help: null,
    is_plugin: false,
    plugin_version: null,
    plugin_author: null,
    capabilities: {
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
    auth_fields: [],
  },
  {
    id: "audius",
    name: "Audius",
    tier: "Tier 2 — MVP Online",
    status_label: "Live (Free Streaming)",
    description:
      "Open decentralized music catalog with free 320kbps streaming and zero account required.",
    restriction_note:
      "Downloads depend on individual artist permissions; streaming is free and open.",
    enabled: true,
    implemented_for_streaming: true,
    auth_configured: true,
    auth_help: null,
    is_plugin: false,
    plugin_version: null,
    plugin_author: null,
    capabilities: {
      search: true,
      metadata: true,
      stream_playback: true,
      external_playback_only: false,
      playback_control: true,
      playlists: true,
      download: false,
      offline_cache_allowed: true,
      lyrics: false,
      requires_auth: false,
    },
    auth_fields: [],
  },
  {
    id: "internet_archive",
    name: "Internet Archive",
    tier: "Tier 2 — MVP Online",
    status_label: "Live (Open Archive)",
    description:
      "Open archival audio catalog with free streaming and permitted MP3/FLAC/OGG downloads.",
    restriction_note: "Respects item licenses and polite API rate limits.",
    enabled: true,
    implemented_for_streaming: true,
    auth_configured: true,
    auth_help: null,
    is_plugin: false,
    plugin_version: null,
    plugin_author: null,
    capabilities: {
      search: true,
      metadata: true,
      stream_playback: true,
      external_playback_only: false,
      playback_control: true,
      playlists: false,
      download: true,
      offline_cache_allowed: true,
      lyrics: false,
      requires_auth: false,
    },
    auth_fields: [],
  },
  {
    id: "radio_browser",
    name: "Radio Browser",
    tier: "Tier 2 — MVP Online",
    status_label: "Live (Global Radio)",
    description: "Community-driven directory of free global internet radio stations.",
    restriction_note: "Live streams only; downloads and offline caching are disabled.",
    enabled: true,
    implemented_for_streaming: true,
    auth_configured: true,
    auth_help: null,
    is_plugin: false,
    plugin_version: null,
    plugin_author: null,
    capabilities: {
      search: true,
      metadata: true,
      stream_playback: true,
      external_playback_only: false,
      playback_control: false,
      playlists: false,
      download: false,
      offline_cache_allowed: false,
      lyrics: false,
      requires_auth: false,
    },
    auth_fields: [],
  },
  {
    id: "direct_url",
    name: "Direct Audio URLs & RSS",
    tier: "Tier 2 — MVP Online",
    status_label: "Live (Stream URL)",
    description: "User-supplied HTTPS audio stream links and direct MP3/OGG/FLAC URLs.",
    restriction_note: "URLs are validated against SSRF and private-IP blocklists.",
    enabled: true,
    implemented_for_streaming: true,
    auth_configured: true,
    auth_help: null,
    is_plugin: false,
    plugin_version: null,
    plugin_author: null,
    capabilities: {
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
    auth_fields: [],
  },
];

export interface ProvidersStore {
  providers: ProviderInfo[];
  pluginsDir: string | null;
  loading: boolean;
  error: string | null;
  pluginNotice: string | null;
  refreshProviders: () => Promise<void>;
  refreshPluginsDir: () => Promise<void>;
  toggleProviderEnabled: (providerId: string, enabled: boolean) => Promise<void>;
  saveCredential: (providerId: string, field: string, value: string) => Promise<void>;
  clearCredential: (providerId: string, field: string) => Promise<void>;
  installPluginFromDialog: () => Promise<void>;
  installPluginFromUrl: (url: string) => Promise<void>;
  uninstallPlugin: (providerId: string) => Promise<void>;
  reloadPlugins: () => Promise<void>;
  getProvider: (providerId: string) => ProviderInfo | undefined;
}

export const useProvidersStore = create<ProvidersStore>((set, get) => ({
  providers: [...DEFAULT_PROVIDERS],
  pluginsDir: null,
  loading: false,
  error: null,
  pluginNotice: null,

  refreshProviders: async () => {
    if (!isTauriRuntime()) {
      return;
    }
    set({ loading: true, error: null });
    try {
      const providers = await backendApi.listProviders();
      set({ providers, loading: false });
    } catch (err) {
      set({ loading: false, error: formatBackendError(err) });
    }
  },

  refreshPluginsDir: async () => {
    if (!isTauriRuntime()) {
      return;
    }
    try {
      const pluginsDir = await backendApi.getPluginsDir();
      set({ pluginsDir });
    } catch {
      // Non-fatal if plugins dir cannot be queried
    }
  },

  toggleProviderEnabled: async (providerId, enabled) => {
    set((state) => ({
      providers: state.providers.map((p) => (p.id === providerId ? { ...p, enabled } : p)),
    }));
    if (!isTauriRuntime()) {
      return;
    }
    try {
      await backendApi.setProviderEnabled(providerId, enabled);
      await get().refreshProviders();
    } catch (err) {
      set({ error: formatBackendError(err) });
    }
  },

  saveCredential: async (providerId, field, value) => {
    if (!isTauriRuntime()) {
      return;
    }
    try {
      await backendApi.saveProviderCredential(providerId, field, value);
      await get().refreshProviders();
    } catch (err) {
      set({ error: formatBackendError(err) });
    }
  },

  clearCredential: async (providerId, field) => {
    if (!isTauriRuntime()) {
      return;
    }
    try {
      await backendApi.clearProviderCredential(providerId, field);
      await get().refreshProviders();
    } catch (err) {
      set({ error: formatBackendError(err) });
    }
  },

  installPluginFromDialog: async () => {
    if (!isTauriRuntime()) {
      return;
    }
    set({ error: null, pluginNotice: null });
    try {
      const path = await pickPluginFile();
      if (!path) {
        return;
      }
      const installed = await backendApi.installPluginFromFile(path);
      await get().refreshProviders();
      set({
        pluginNotice: `Installed plugin "${installed.name}" (${installed.plugin_version ?? "1.0.0"}).`,
      });
    } catch (err) {
      set({ error: formatBackendError(err) });
    }
  },

  installPluginFromUrl: async (url) => {
    const trimmed = url.trim();
    if (!isTauriRuntime() || !trimmed) {
      return;
    }
    set({ error: null, pluginNotice: null });
    try {
      const installed = await backendApi.installPluginFromUrl(trimmed);
      await get().refreshProviders();
      set({
        pluginNotice: `Installed plugin "${installed.name}" (${installed.plugin_version ?? "1.0.0"}).`,
      });
    } catch (err) {
      set({ error: formatBackendError(err) });
    }
  },

  uninstallPlugin: async (providerId) => {
    if (!isTauriRuntime()) {
      return;
    }
    set({ error: null, pluginNotice: null });
    try {
      await backendApi.uninstallPlugin(providerId);
      await get().refreshProviders();
      set({ pluginNotice: `Uninstalled plugin "${providerId}".` });
    } catch (err) {
      set({ error: formatBackendError(err) });
    }
  },

  reloadPlugins: async () => {
    if (!isTauriRuntime()) {
      return;
    }
    set({ error: null, pluginNotice: null });
    try {
      const count = await backendApi.reloadPlugins();
      await get().refreshProviders();
      set({ pluginNotice: `Reloaded ${count} provider plugin${count === 1 ? "" : "s"}.` });
    } catch (err) {
      set({ error: formatBackendError(err) });
    }
  },

  getProvider: (providerId) => get().providers.find((p) => p.id === providerId),
}));
