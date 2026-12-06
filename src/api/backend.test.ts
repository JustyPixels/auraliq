import { describe, expect, it } from "vitest";
import { formatBackendError } from "./backend";

describe("formatBackendError", () => {
  it("extracts and cleans Tauri AppError objects instead of returning [object Object]", () => {
    const err = {
      code: "PROVIDER_ERROR",
      message:
        "provider error: Add your free Jamendo Client ID in Settings -> Providers to search Jamendo.",
    };
    expect(formatBackendError(err)).toBe(
      "Add your free Jamendo Client ID in Settings -> Providers to search Jamendo.",
    );
  });

  it("formats Error instances and plain strings", () => {
    expect(formatBackendError(new Error("Network down"))).toBe("Network down");
    expect(formatBackendError("Timeout")).toBe("Timeout");
  });

  it("serializes unknown objects without a message field", () => {
    expect(formatBackendError({ status: 503 })).toBe('{"status":503}');
  });
});
