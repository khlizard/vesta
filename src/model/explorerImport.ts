// Explorer.Import: which Explorer tabs become Vesta tabs, and what the dialog shows.
// Spec: docs/spec/navigation.md「Explorer の取り込み」

import type { ExplorerTab, ExplorerTarget, FolderInfo } from "../api/types";
import { normPath } from "./paths";

export interface ImportRow {
  name: string;
  /** The file system path; null for places that have none (PC, ごみ箱, ...). */
  path: string | null;
  /** The row's first tab is in another Explorer window than the row above's. */
  windowStart: boolean;
  /** The Explorer tabs (indexes into `tabs`) that show the row's place: the first, then its duplicates. */
  tabs: number[];
}

export interface ImportChoices {
  /** One row per place that would become a new tab, in the order of the Explorer tabs. */
  rows: ImportRow[];
  /** Explorer tabs without a row of their own: open in Vesta already, or on the same place as a row. */
  duplicates: number;
  /** Explorer tabs whose place a Vesta tab shows already. */
  alreadyOpen: number[];
}

/** What the dialog offers for `tabs`, given the locations of the Vesta tabs. */
export function importChoices(tabs: ExplorerTab[], openLocations: string[]): ImportChoices {
  const open = new Set(openLocations.map(normPath));
  const rows: ImportRow[] = [];
  const rowOf = new Map<string, ImportRow>();
  const alreadyOpen: number[] = [];
  tabs.forEach((t, i) => {
    const key = normPath(t.folder.location);
    if (open.has(key)) {
      alreadyOpen.push(i);
      return;
    }
    const row = rowOf.get(key);
    if (row) {
      row.tabs.push(i);
      return;
    }
    const prev = rows[rows.length - 1] as ImportRow | undefined;
    const fresh: ImportRow = {
      name: t.folder.displayName,
      path: t.folder.fsPath,
      windowStart: prev !== undefined && tabs[prev.tabs[0]].hwnd !== t.hwnd,
      tabs: [i],
    };
    rows.push(fresh);
    rowOf.set(key, fresh);
  });
  return { rows, duplicates: tabs.length - rows.length, alreadyOpen };
}

export interface ImportPlan {
  /** Folders to open in new tabs, in the order of the rows. */
  open: FolderInfo[];
  /** Explorer tabs closed without a tab of their own (see `ImportChoices.duplicates`). */
  duplicates: number;
  /** Explorer tabs to close: those of the chosen rows, and those open in Vesta already. */
  close: ExplorerTarget[];
}

/** What confirming the dialog with the rows `chosen` (indexes into the rows) checked does. */
export function importPlan(tabs: ExplorerTab[], openLocations: string[], chosen: number[]): ImportPlan {
  const { rows, alreadyOpen } = importChoices(tabs, openLocations);
  const picked = [...new Set(chosen)]
    .filter((i) => i >= 0 && i < rows.length)
    .sort((a, b) => a - b)
    .map((i) => rows[i]);
  const closing = [...picked.flatMap((r) => r.tabs), ...alreadyOpen].sort((a, b) => a - b);
  const close = closing.map((i) => ({ hwnd: tabs[i].hwnd, location: tabs[i].folder.location }));
  return {
    open: picked.map((r) => tabs[r.tabs[0]].folder),
    duplicates: close.length - picked.length,
    close,
  };
}

/** The status bar text after taking in. `left`: Explorer tabs that could not be closed. */
export function importMessage(plan: ImportPlan, left: number): string {
  let text = `Explorer から ${plan.open.length} 個のフォルダを取り込みました`;
  if (plan.duplicates > 0) text += `（重複フォルダ ${plan.duplicates} 件）`;
  if (left > 0) text += `。${left} 個の Explorer のタブは閉じられませんでした`;
  return text;
}
