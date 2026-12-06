import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { DEFAULT_PROVIDERS, useProvidersStore } from "../stores/useProvidersStore";
import { SearchPage } from "./SearchPage";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn().mockResolvedValue([]),
  convertFileSrc: vi.fn((p: string) => p),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn(),
  save: vi.fn(),
}));

describe("SearchPage", () => {
  beforeEach(() => {
    useProvidersStore.setState({ providers: [...DEFAULT_PROVIDERS], error: null });
  });

  it("supports local filters, free built-in source chips, Back button, and dynamic plugins", () => {
    render(<SearchPage />);

    expect(screen.getByLabelText("Filter by genre")).toBeInTheDocument();
    expect(screen.getByLabelText("Filter by duration")).toBeInTheDocument();

    const favBtn = screen.getByRole("button", { name: "Favorites Only" });
    fireEvent.click(favBtn);
    expect(favBtn).toHaveAttribute("aria-pressed", "true");

    expect(screen.getByRole("button", { name: "Audius" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Internet Archive" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Radio Browser" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /YouTube/i })).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Internet Archive" }));
    expect(screen.getByText("Desktop Runtime Required for Online Search")).toBeInTheDocument();

    const backBtn = screen.getByRole("button", { name: "Back to previous source" });
    expect(backBtn).toBeInTheDocument();
    fireEvent.click(backBtn);

    expect(screen.getByRole("button", { name: "Local Library" })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    expect(screen.getByLabelText("Filter by genre")).toBeInTheDocument();

    act(() => {
      useProvidersStore.setState({
        providers: [
          ...DEFAULT_PROVIDERS,
          {
            id: "jamendo",
            name: "Jamendo",
            tier: "Plugin — BYOK Open Catalog",
            status_label: "Plugin (BYOK Client ID)",
            description: "Jamendo plugin",
            restriction_note: "BYOK",
            enabled: true,
            implemented_for_streaming: true,
            auth_configured: false,
            auth_help: null,
            is_plugin: true,
            plugin_version: "1.0.0",
            plugin_author: "Community",
            capabilities: {
              search: true,
              metadata: true,
              stream_playback: true,
              external_playback_only: false,
              playback_control: true,
              playlists: true,
              download: true,
              offline_cache_allowed: true,
              lyrics: false,
              requires_auth: true,
            },
            auth_fields: [{ key: "client_id", label: "Jamendo Client ID", is_secret: true }],
          },
        ],
      });
    });

    expect(screen.getByRole("button", { name: "Jamendo (Plugin)" })).toBeInTheDocument();
  });
});
