// Explorer.Import: taking in the folders of the Explorer windows.
// Spec: docs/spec/navigation.md「Explorer の取り込み」

import { backend } from "../api/backend";
import type { ExplorerTab } from "../api/types";
import { importMessage, importPlan } from "../model/explorerImport";
import { errorText } from "../model/input";
import { openExplorerDialog } from "./dialogs";
import { setMessage } from "./message";
import { openNewTabs } from "./navigation";
import { getState } from "./store";

/** Lists the Explorer tabs and lets the user pick the ones to take in. */
export async function startExplorerImport() {
  try {
    const tabs = await backend.explorerTabs();
    if (tabs.length === 0) setMessage("開いている Explorer はありません");
    else openExplorerDialog(tabs);
  } catch (e) {
    setMessage(errorText(e));
  }
}

/**
 * Takes in the dialog's rows `chosen` (the dialog showed `tabs`) and closes their Explorer tabs,
 * with those whose folder Vesta has open already.
 */
export async function importExplorer(tabs: ExplorerTab[], chosen: number[]) {
  const plan = importPlan(
    tabs,
    getState().tabs.tabs.map((t) => t.location),
    chosen,
  );
  if (plan.close.length === 0) return;
  // The tabs are there at once; Explorer is closed without waiting for the listings.
  const loading = openNewTabs(plan.open);
  const left = await backend.closeExplorerTabs(plan.close);
  setMessage(importMessage(plan, left));
  await loading;
}
