import { describe, expect, it, vi } from "vitest";

const backend = vi.hoisted(() => ({
  readState: vi.fn(),
  writeState: vi.fn(),
  logLine: vi.fn(),
}));
vi.mock("../api/backend", () => ({ backend }));

import { readStateFile, writeStateFile } from "./stateFile";
import { getState } from "./store";

describe("state files", () => {
  it("writes a file that was read or did not exist", async () => {
    backend.readState.mockResolvedValueOnce('{"a":1}').mockResolvedValueOnce(null);
    backend.writeState.mockResolvedValue(undefined);
    expect(await readStateFile("config", "オプション")).toBe('{"a":1}');
    expect(await readStateFile("folders", "表示")).toBeNull();
    await writeStateFile("config", "{}");
    await writeStateFile("folders", "{}");
    expect(backend.writeState).toHaveBeenCalledWith("config", "{}");
    expect(backend.writeState).toHaveBeenCalledWith("folders", "{}");
  });

  it("does not write a file that could not be opened, and says so", async () => {
    backend.readState.mockRejectedValueOnce("アクセスが拒否されました。");
    backend.writeState.mockClear();
    backend.logLine.mockResolvedValue(undefined);
    expect(await readStateFile("session", "前回のタブ")).toBeNull();
    expect(getState().message).toContain("session.json");
    await writeStateFile("session", "{}");
    expect(backend.writeState).not.toHaveBeenCalled();
    expect(backend.logLine).toHaveBeenCalled();
  });
});
