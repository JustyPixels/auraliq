import { beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_PROVIDERS, useProvidersStore } from "./useProvidersStore";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn().mockResolvedValue([]),
  convertFileSrc: vi.fn((p: string) => p),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
  save: vi.fn(),
}));

describe("useProvidersStore", () => {
  beforeEach(() => {
    useProvidersStore.setState({ providers: [...DEFAULT_PROVIDERS], error: null });
  });

  it("includes only free zero-account providers in Auraliq Base", () => {
    const ids = useProvidersStore
      .getState()
      .providers.map((p) => p.id)
      .sort();
    expect(ids).toEqual(["audius", "direct_url", "internet_archive", "local", "radio_browser"]);

    for (const p of useProvidersStore.getState().providers) {
      expect(p.capabilities.requires_auth).toBe(false);
      expect(p.is_plugin).toBe(false);
    }

    const rb = useProvidersStore.getState().getProvider("radio_browser");
    expect(rb?.capabilities.download).toBe(false);
    expect(rb?.capabilities.offline_cache_allowed).toBe(false);

    const audius = useProvidersStore.getState().getProvider("audius");
    expect(audius?.implemented_for_streaming).toBe(true);
  });

  it("toggles provider enabled state cleanly", async () => {
    await useProvidersStore.getState().toggleProviderEnabled("audius", false);
    expect(useProvidersStore.getState().getProvider("audius")?.enabled).toBe(false);
  });
});
