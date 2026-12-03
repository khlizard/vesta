import { describe, expect, it } from "vitest";
import type { ExplorerTab } from "../api/types";
import { importChoices, importMessage, importPlan } from "./explorerImport";

const PC = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";

function tab(hwnd: number, location: string, fsPath: string | null = location): ExplorerTab {
  const name = location.split("\\").pop() ?? location;
  return {
    hwnd,
    folder: { location, displayName: name, fsPath, parent: null, syncRoot: false, syncRootPath: null },
  };
}

// Window 1: a, b. Window 2: A (same as a), c, d.
const tabs = [tab(1, "C:\\a"), tab(1, "C:\\b"), tab(2, "c:\\A\\"), tab(2, "C:\\c"), tab(2, "C:\\d")];

describe("importChoices", () => {
  it("has a row for each place not open in Vesta, and counts the rest as duplicates", () => {
    const c = importChoices(tabs, ["C:\\B"]);
    expect(c.rows.map((r) => r.name)).toEqual(["a", "c", "d"]);
    expect(c.rows.map((r) => r.tabs)).toEqual([[0, 2], [3], [4]]);
    expect(c.alreadyOpen).toEqual([1]);
    expect(c.duplicates).toBe(2);
  });

  it("starts a group where the window changes", () => {
    expect(importChoices(tabs, []).rows.map((r) => r.windowStart)).toEqual([false, false, true, false]);
  });

  it("shows no path for places without one", () => {
    expect(importChoices([tab(1, PC, null)], []).rows[0].path).toBeNull();
  });

  it("has no rows when every place is open already", () => {
    const c = importChoices(tabs.slice(0, 2), ["C:\\a", "C:\\b"]);
    expect(c.rows).toEqual([]);
    expect(c.duplicates).toBe(2);
  });
});

describe("importPlan", () => {
  it("opens the chosen rows and closes their tabs with the duplicates", () => {
    const plan = importPlan(tabs, ["C:\\B"], [2, 0]);
    expect(plan.open.map((f) => f.location)).toEqual(["C:\\a", "C:\\d"]);
    expect(plan.close.map((t) => t.location)).toEqual(["C:\\a", "C:\\b", "c:\\A\\", "C:\\d"]);
    expect(plan.duplicates).toBe(2);
  });

  it("leaves the duplicates of a row that was not chosen", () => {
    const plan = importPlan(tabs, [], [1]);
    expect(plan.open.map((f) => f.location)).toEqual(["C:\\b"]);
    expect(plan.close).toEqual([{ hwnd: 1, location: "C:\\b" }]);
    expect(plan.duplicates).toBe(0);
  });

  it("still closes the tabs open in Vesta when nothing is chosen", () => {
    const plan = importPlan(tabs, ["C:\\c"], []);
    expect(plan.open).toEqual([]);
    expect(plan.close).toEqual([{ hwnd: 2, location: "C:\\c" }]);
    expect(importPlan(tabs, [], []).close).toEqual([]);
  });
});

describe("importMessage", () => {
  it("says what was taken in, the duplicates and what stayed open", () => {
    const plan = importPlan(tabs, ["C:\\B"], [0, 1, 2]);
    expect(importMessage(plan, 0)).toBe("Explorer から 3 個のフォルダを取り込みました（重複フォルダ 2 件）");
    expect(importMessage({ ...plan, duplicates: 0 }, 2)).toBe(
      "Explorer から 3 個のフォルダを取り込みました。2 個の Explorer のタブは閉じられませんでした",
    );
  });
});
