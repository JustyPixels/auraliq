import { ArrowDown, ArrowUp, Eye, EyeOff, Pin, RefreshCw, RotateCcw } from "lucide-react";
import { useEffect, useState } from "react";
import { isTauriRuntime } from "../api/backend";
import { Badge } from "../components/Badge";
import { Button } from "../components/Button";
import { CustomCssEditor } from "../components/CustomCssEditor";
import { EqualizerPanel } from "../components/EqualizerPanel";
import { Panel } from "../components/Panel";
import { Slider } from "../components/Slider";
import { ThemeEditor } from "../components/ThemeEditor";
import { ThemePicker } from "../components/ThemePicker";
import type { RuntimeStatus } from "../hooks/useAppInfo";
import { NAV_ITEMS, type NavSectionId } from "../layouts/nav";
import {
  LOCKED_NAV_SECTIONS,
  MAX_SIDEBAR_WIDTH,
  MIN_SIDEBAR_WIDTH,
  useLayoutStore,
} from "../stores/useLayoutStore";
import { usePlayerStore } from "../stores/usePlayerStore";
import { useProvidersStore } from "../stores/useProvidersStore";
import { useThemeStore } from "../stores/useThemeStore";
import {
  formatKeyEvent,
  SHORTCUT_DEFINITIONS,
  type ShortcutActionId,
  useShortcutsStore,
} from "../stores/useShortcutsStore";
import type { VisualizerStyle } from "../types/music";
import type { AppInfo } from "../types/system";

type SettingsTab = "appearance" | "playback" | "layout" | "providers" | "shortcuts" | "system";

interface SettingsPageProps {
  appInfo: AppInfo | null;
  runtimeStatus: RuntimeStatus;
}

const NAV_MAP = new Map(NAV_ITEMS.map((item) => [item.id, item]));

export function SettingsPage({ appInfo, runtimeStatus }: SettingsPageProps) {
  const [activeTab, setActiveTab] = useState<SettingsTab>("appearance");
  const [capturingId, setCapturingId] = useState<ShortcutActionId | null>(null);
  const [secretInputs, setSecretInputs] = useState<Record<string, string>>({});
  const [pluginUrlInput, setPluginUrlInput] = useState("");

  const {
    defaultLandingPage,
    sidebarWidth,
    navOrder,
    hiddenSections,
    pinnedSections,
    setDefaultLandingPage,
    setSidebarWidth,
    togglePinSection,
    toggleHideSection,
    moveNavSection,
    resetLayout,
  } = useLayoutStore();
  const safeResetCustomization = useThemeStore((state) => state.safeResetCustomization);

  const { bindings, setBinding, resetShortcuts } = useShortcutsStore();
  const {
    audioDevices,
    selectedAudioDevice,
    notificationsEnabled,
    visualizerStyle,
    lowPerformanceVisualizer,
    refreshAudioDevices,
    selectAudioDevice,
    setNotificationsEnabled,
    setVisualizerStyle,
    setLowPerformanceVisualizer,
  } = usePlayerStore();
  const {
    providers,
    pluginsDir,
    error: providerError,
    pluginNotice,
    toggleProviderEnabled,
    saveCredential,
    clearCredential,
    installPluginFromDialog,
    installPluginFromUrl,
    uninstallPlugin,
    reloadPlugins,
  } = useProvidersStore();
  const inTauri = isTauriRuntime();

  useEffect(() => {
    if (!capturingId) {
      return;
    }

    const handleCapture = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.key === "Escape") {
        setCapturingId(null);
        return;
      }
      const formatted = formatKeyEvent(event);
      if (formatted) {
        setBinding(capturingId, formatted);
        setCapturingId(null);
      }
    };

    window.addEventListener("keydown", handleCapture, { capture: true });
    return () => window.removeEventListener("keydown", handleCapture, { capture: true });
  }, [capturingId, setBinding]);

  const visibleSections = NAV_ITEMS.filter((item) => !hiddenSections.includes(item.id));

  return (
    <>
      <div className="aq-tabs" role="tablist" aria-label="Settings categories">
        {(
          [
            ["appearance", "Appearance"],
            ["playback", "Playback"],
            ["layout", "Layout & Sidebar"],
            ["providers", "Providers"],
            ["shortcuts", "Shortcuts"],
            ["system", "System"],
          ] as const
        ).map(([id, label]) => (
          <Button
            key={id}
            size="sm"
            variant="ghost"
            active={activeTab === id}
            role="tab"
            aria-selected={activeTab === id}
            onClick={() => setActiveTab(id)}
          >
            {label}
          </Button>
        ))}
      </div>

      {activeTab === "appearance" && (
        <>
          <Panel
            title="Appearance & Themes"
            ledActive
            headerActions={
              <Button size="sm" variant="secondary" onClick={safeResetCustomization}>
                <RotateCcw size={14} />
                Safe Reset
              </Button>
            }
          >
            <ThemePicker />
          </Panel>

          <Panel title="Theme Editor" ledActive>
            <ThemeEditor />
          </Panel>

          <Panel title="Safe Live CSS Editor">
            <CustomCssEditor />
          </Panel>
        </>
      )}

      {activeTab === "playback" && (
        <>
          <div className="aq-grid-2">
            <Panel
              title="Audio Output Device"
              ledActive={inTauri}
              headerActions={
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={!inTauri}
                  title={!inTauri ? "Requires desktop Tauri runtime" : "Refresh output devices"}
                  onClick={() => void refreshAudioDevices()}
                >
                  <RefreshCw size={14} />
                  Refresh
                </Button>
              }
            >
              <div style={{ display: "flex", flexDirection: "column", gap: "0.75rem" }}>
                <label htmlFor="aq-audio-device" className="aq-kv-label">
                  Selected Output Device
                </label>
                <select
                  id="aq-audio-device"
                  className="aq-select"
                  disabled={!inTauri}
                  value={selectedAudioDevice ?? ""}
                  onChange={(e) => void selectAudioDevice(e.target.value || null)}
                >
                  <option value="">System Default</option>
                  {audioDevices.map((dev) => (
                    <option key={dev.name} value={dev.name}>
                      {dev.name} {dev.is_default ? "(Default)" : ""}
                    </option>
                  ))}
                </select>
                <span style={{ fontSize: "0.78rem", color: "var(--aq-muted)" }}>
                  Automatic fallback to System Default activates if a selected device disconnects.
                </span>
              </div>
            </Panel>

            <Panel title="Notifications & Visualizer" ledActive>
              <div style={{ display: "flex", flexDirection: "column", gap: "0.85rem" }}>
                <div className="aq-row-wrap">
                  <Button
                    size="sm"
                    variant="secondary"
                    active={notificationsEnabled}
                    onClick={() => setNotificationsEnabled(!notificationsEnabled)}
                  >
                    Playback Notifications: {notificationsEnabled ? "On" : "Off"}
                  </Button>
                  <Button
                    size="sm"
                    variant="secondary"
                    active={lowPerformanceVisualizer}
                    onClick={() => setLowPerformanceVisualizer(!lowPerformanceVisualizer)}
                  >
                    Low-Performance Visualizer: {lowPerformanceVisualizer ? "On" : "Off"}
                  </Button>
                </div>

                <div className="aq-row-wrap">
                  <span className="aq-kv-label" style={{ margin: 0 }}>
                    Visualizer Style:
                  </span>
                  {(
                    [
                      ["bars", "Retro Bars"],
                      ["scope", "CRT Scope"],
                      ["cassette", "Cassette Reels"],
                      ["vu", "Dual VU"],
                      ["crt-matrix", "CRT Matrix"],
                    ] as readonly [VisualizerStyle, string][]
                  ).map(([id, label]) => (
                    <Button
                      key={id}
                      size="sm"
                      variant="secondary"
                      active={visualizerStyle === id}
                      onClick={() => setVisualizerStyle(id)}
                    >
                      {label}
                    </Button>
                  ))}
                </div>
              </div>
            </Panel>
          </div>

          <Panel title="Equalizer, ReplayGain, Gapless & Lyrics" ledActive>
            <EqualizerPanel />
          </Panel>
        </>
      )}

      {activeTab === "layout" && (
        <Panel
          title="Layout & Sidebar Customization"
          ledActive
          headerActions={
            <Button size="sm" variant="secondary" onClick={resetLayout}>
              <RotateCcw size={14} />
              Reset Layout
            </Button>
          }
        >
          <div style={{ display: "flex", flexDirection: "column", gap: "1.1rem" }}>
            <div className="aq-grid-2">
              <div className="aq-kv-item">
                <label htmlFor="aq-landing-select" className="aq-kv-label">
                  Default Landing Page
                </label>
                <select
                  id="aq-landing-select"
                  className="aq-select"
                  value={defaultLandingPage}
                  onChange={(e) => setDefaultLandingPage(e.target.value as NavSectionId)}
                >
                  {visibleSections.map((item) => (
                    <option key={item.id} value={item.id}>
                      {item.label}
                    </option>
                  ))}
                </select>
              </div>

              <div className="aq-kv-item">
                <span className="aq-kv-label">Sidebar Width ({sidebarWidth}px)</span>
                <Slider
                  label="Sidebar width"
                  min={MIN_SIDEBAR_WIDTH}
                  max={MAX_SIDEBAR_WIDTH}
                  value={sidebarWidth}
                  onChange={(e) => setSidebarWidth(Number(e.target.value))}
                />
              </div>
            </div>

            <div style={{ display: "flex", flexDirection: "column", gap: "0.45rem" }}>
              {navOrder.map((id, index) => {
                const item = NAV_MAP.get(id);
                if (!item) {
                  return null;
                }
                const isLocked = LOCKED_NAV_SECTIONS.includes(id);
                const isHidden = hiddenSections.includes(id);
                const isPinned = pinnedSections.includes(id);

                return (
                  <div key={id} className="aq-list-row">
                    <div className="aq-row-wrap">
                      <strong>{item.label}</strong>
                      <Badge>{item.group}</Badge>
                      {isPinned && <Badge tone="accent">Pinned</Badge>}
                      {isHidden && <Badge tone="warn">Hidden</Badge>}
                    </div>

                    <div className="aq-row-wrap">
                      <Button
                        size="icon"
                        variant="ghost"
                        aria-label={`Move ${item.label} up`}
                        disabled={index === 0}
                        onClick={() => moveNavSection(id, "up")}
                      >
                        <ArrowUp size={14} />
                      </Button>
                      <Button
                        size="icon"
                        variant="ghost"
                        aria-label={`Move ${item.label} down`}
                        disabled={index === navOrder.length - 1}
                        onClick={() => moveNavSection(id, "down")}
                      >
                        <ArrowDown size={14} />
                      </Button>
                      <Button
                        size="icon"
                        variant="ghost"
                        active={isPinned}
                        aria-label={isPinned ? `Unpin ${item.label}` : `Pin ${item.label}`}
                        onClick={() => togglePinSection(id)}
                      >
                        <Pin size={14} />
                      </Button>
                      <Button
                        size="icon"
                        variant="ghost"
                        disabled={isLocked}
                        title={isLocked ? `${item.label} cannot be hidden` : undefined}
                        aria-label={isHidden ? `Show ${item.label}` : `Hide ${item.label}`}
                        onClick={() => toggleHideSection(id)}
                      >
                        {isHidden ? <EyeOff size={14} /> : <Eye size={14} />}
                      </Button>
                    </div>
                  </div>
                );
              })}
            </div>
          </div>
        </Panel>
      )}

      {activeTab === "providers" && (
        <>
          <Panel
            title="Provider Plugin SDK"
            ledActive={inTauri}
            badge={<Badge tone="accent">v1</Badge>}
            headerActions={
              <div className="aq-row-wrap">
                <Button
                  size="sm"
                  variant="primary"
                  disabled={!inTauri}
                  onClick={() => void installPluginFromDialog()}
                >
                  Install Plugin (.json)
                </Button>
                <Button
                  size="sm"
                  variant="secondary"
                  disabled={!inTauri}
                  onClick={() => void reloadPlugins()}
                >
                  <RefreshCw size={14} />
                  Reload Plugins
                </Button>
              </div>
            }
          >
            <div style={{ display: "flex", flexDirection: "column", gap: "0.75rem" }}>
              <p style={{ margin: 0, fontSize: "0.85rem", color: "var(--aq-muted)" }}>
                Auraliq Base includes only free, zero-account providers (Local, Audius, Internet
                Archive, Radio Browser, Direct URLs). Install standalone{" "}
                <code>.auraliq-plugin.json</code> manifests for API-key platforms (Jamendo,
                Freesound, YouTube, Spotify, or custom sources).
              </p>
              <form
                className="aq-row-wrap"
                onSubmit={(e) => {
                  e.preventDefault();
                  void installPluginFromUrl(pluginUrlInput).then(() => setPluginUrlInput(""));
                }}
              >
                <input
                  type="url"
                  className="aq-input"
                  style={{ flex: 1, minWidth: "220px" }}
                  placeholder="https://example.com/my-provider.auraliq-plugin.json"
                  aria-label="Plugin manifest HTTPS URL"
                  disabled={!inTauri}
                  value={pluginUrlInput}
                  onChange={(e) => setPluginUrlInput(e.target.value)}
                />
                <Button
                  type="submit"
                  size="sm"
                  variant="secondary"
                  disabled={!inTauri || !pluginUrlInput.trim()}
                >
                  Install URL
                </Button>
              </form>
              {pluginsDir && (
                <div style={{ fontSize: "0.76rem", color: "var(--aq-muted)" }}>
                  Plugins folder: <code>{pluginsDir}</code>
                </div>
              )}
              {pluginNotice && (
                <p role="status" style={{ color: "var(--aq-accent)", margin: 0 }}>
                  {pluginNotice}
                </p>
              )}
            </div>
          </Panel>

          <Panel title="Music Source Capabilities & Credentials" ledActive={inTauri}>
            {providerError && (
              <p role="alert" style={{ color: "var(--aq-warn)", marginTop: 0 }}>
                {providerError}
              </p>
            )}
            <div className="aq-provider-grid">
              {providers.map((provider) => (
                <article key={provider.id} className="aq-provider-card">
                  <div className="aq-row-wrap" style={{ justifyContent: "space-between" }}>
                    <div className="aq-row-wrap">
                      <span
                        className={`aq-led ${provider.enabled ? "aq-led--on" : ""}`}
                        aria-hidden="true"
                      />
                      <strong>{provider.name}</strong>
                      {provider.is_plugin ? (
                        <Badge tone="accent">Plugin v{provider.plugin_version ?? "1.0.0"}</Badge>
                      ) : (
                        <Badge>Built-in Free</Badge>
                      )}
                    </div>
                    <div className="aq-row-wrap">
                      <Badge tone="accent">{provider.status_label}</Badge>
                      <Button
                        size="sm"
                        variant="secondary"
                        active={provider.enabled}
                        disabled={!inTauri || provider.id === "local"}
                        title={
                          !inTauri
                            ? "Requires desktop Tauri runtime"
                            : provider.id === "local"
                              ? "Local Library is always enabled"
                              : undefined
                        }
                        onClick={() => void toggleProviderEnabled(provider.id, !provider.enabled)}
                      >
                        {provider.enabled ? "Enabled" : "Disabled"}
                      </Button>
                      {provider.is_plugin && (
                        <Button
                          size="sm"
                          variant="ghost"
                          disabled={!inTauri}
                          aria-label={`Uninstall ${provider.name}`}
                          onClick={() => void uninstallPlugin(provider.id)}
                        >
                          Uninstall
                        </Button>
                      )}
                    </div>
                  </div>
                  <span style={{ fontSize: "0.78rem", color: "var(--aq-muted)" }}>
                    {provider.tier}
                    {provider.plugin_author ? ` • by ${provider.plugin_author}` : ""}
                  </span>
                  <p style={{ margin: 0, fontSize: "0.86rem", lineHeight: 1.45 }}>
                    {provider.description}
                  </p>
                  <div className="aq-row-wrap">
                    <Badge>Search: {provider.capabilities.search ? "Yes" : "No"}</Badge>
                    <Badge>
                      Stream:{" "}
                      {provider.capabilities.stream_playback
                        ? "In-App"
                        : provider.capabilities.external_playback_only
                          ? "External/Embed"
                          : "No"}
                    </Badge>
                    <Badge>DL: {provider.capabilities.download ? "Permitted" : "No"}</Badge>
                    <Badge>
                      Cache: {provider.capabilities.offline_cache_allowed ? "Allowed" : "No"}
                    </Badge>
                  </div>
                  {provider.auth_fields.length > 0 && (
                    <div
                      style={{
                        display: "flex",
                        flexDirection: "column",
                        gap: "0.45rem",
                        marginTop: "0.25rem",
                      }}
                    >
                      {provider.auth_help && (
                        <span style={{ fontSize: "0.76rem", color: "var(--aq-secondary-accent)" }}>
                          {provider.auth_help}
                        </span>
                      )}
                      {provider.auth_fields.map((field) => {
                        const keyId = `${provider.id}:${field.key}`;
                        return (
                          <div key={keyId} className="aq-row-wrap">
                            <input
                              type={field.is_secret ? "password" : "text"}
                              className="aq-input"
                              style={{ flex: 1, minWidth: "140px" }}
                              placeholder={
                                provider.auth_configured
                                  ? "Stored in Windows Credential Manager"
                                  : field.label
                              }
                              aria-label={field.label}
                              disabled={!inTauri}
                              value={secretInputs[keyId] ?? ""}
                              onChange={(e) =>
                                setSecretInputs((prev) => ({ ...prev, [keyId]: e.target.value }))
                              }
                            />
                            <Button
                              size="sm"
                              variant="secondary"
                              disabled={!inTauri || !(secretInputs[keyId] ?? "").trim()}
                              onClick={() => {
                                const val = secretInputs[keyId] ?? "";
                                void saveCredential(provider.id, field.key, val).then(() => {
                                  setSecretInputs((prev) => ({ ...prev, [keyId]: "" }));
                                });
                              }}
                            >
                              Save
                            </Button>
                            {provider.auth_configured && (
                              <Button
                                size="sm"
                                variant="ghost"
                                disabled={!inTauri}
                                onClick={() => void clearCredential(provider.id, field.key)}
                              >
                                Clear
                              </Button>
                            )}
                          </div>
                        );
                      })}
                    </div>
                  )}
                  <p style={{ margin: 0, fontSize: "0.76rem", color: "var(--aq-muted)" }}>
                    {provider.restriction_note}
                  </p>
                </article>
              ))}
            </div>
          </Panel>
        </>
      )}

      {activeTab === "shortcuts" && (
        <Panel
          title="Keyboard Shortcuts"
          headerActions={
            <Button size="sm" variant="secondary" onClick={resetShortcuts}>
              <RotateCcw size={14} />
              Reset Shortcuts
            </Button>
          }
        >
          <div style={{ display: "flex", flexDirection: "column", gap: "0.45rem" }}>
            {SHORTCUT_DEFINITIONS.map((def) => {
              const isCapturing = capturingId === def.id;
              return (
                <div key={def.id} className="aq-list-row">
                  <span>{def.label}</span>
                  <div className="aq-row-wrap">
                    <kbd className="aq-kbd">
                      {isCapturing ? "Press key (Esc cancels)..." : bindings[def.id]}
                    </kbd>
                    <Button
                      size="sm"
                      variant="secondary"
                      active={isCapturing}
                      onClick={() => setCapturingId(isCapturing ? null : def.id)}
                    >
                      {isCapturing ? "Cancel" : "Rebind"}
                    </Button>
                  </div>
                </div>
              );
            })}
          </div>
        </Panel>
      )}

      {activeTab === "system" && (
        <Panel title="System & Runtime" badge={<Badge>{runtimeStatus}</Badge>} ledActive>
          <div className="aq-kv-list">
            <div className="aq-kv-item">
              <span className="aq-kv-label">Application</span>
              <span className="aq-kv-val">{appInfo?.name ?? "Auraliq"}</span>
            </div>
            <div className="aq-kv-item">
              <span className="aq-kv-label">Version</span>
              <span className="aq-kv-val">{appInfo?.version ?? "0.1.0"}</span>
            </div>
            <div className="aq-kv-item">
              <span className="aq-kv-label">Platform</span>
              <span className="aq-kv-val">
                {appInfo ? `${appInfo.platform} (${appInfo.arch})` : "web-preview"}
              </span>
            </div>
          </div>
        </Panel>
      )}
    </>
  );
}
