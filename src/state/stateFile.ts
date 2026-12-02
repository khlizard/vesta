// Reading and writing the app's own files in var/ (session.json, config.json, folders.json).
// Spec: docs/spec/config.md「置き場所」

import { backend } from "../api/backend";
import { errorText } from "../model/input";
import { logLine, saveFailed } from "./log";
import { setMessage } from "./message";

/** Files that exist but could not be opened this run: their content may be fine, so they are not written. */
const unreadable = new Set<string>();

/**
 * Reads `var/<name>.json`. null when there is none, and when it could not be opened (another
 * program holds it, no permission): the app then starts with defaults and leaves the file alone
 * for this run. `what` names it for the status bar.
 */
export async function readStateFile(name: string, what: string): Promise<string | null> {
  try {
    return await backend.readState(name);
  } catch (e) {
    unreadable.add(name);
    logLine(`${name}.json could not be opened; not written this run`, e);
    setMessage(
      `${what}（${name}.json）を開けませんでした。既定の状態で始め、このファイルは保存しません: ${errorText(e)}`,
      15000,
    );
    return null;
  }
}

/** Writes `var/<name>.json`, unless it could not be read at startup. A failure goes to the status bar and the log. */
export async function writeStateFile(name: string, json: string): Promise<void> {
  if (unreadable.has(name)) return;
  await backend.writeState(name, json).catch(saveFailed(`${name}.json`));
}
