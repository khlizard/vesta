// Automatic updates (Velopack). Spec: docs/spec/update.md

import { backend } from "../api/backend";
import { errorText } from "../model/input";
import { logLine } from "./log";
import { setMessage } from "./message";
import { flushState } from "./session";
import { mayClose } from "./exclusive";
import { getState, setState } from "./store";

/** When to check: GitHub Releases, or the Dropbox folder of a development build (only read from disk). */
const SCHEDULE = {
  release: { first: 5_000, every: 6 * 60 * 60 * 1000 },
  devFeed: { first: 20_000, every: 10 * 60 * 1000 },
};

let started = false;
/** The last failure written to the log: the same one is not written again at every check. */
let lastError = "";

async function check() {
  if (getState().updateReady) return;
  // Offline, rate-limited, not installed by Velopack, the Dropbox folder not synced yet...:
  // stay quiet and try again next time.
  const version = await backend.updateCheck().catch((e) => {
    const text = errorText(e);
    if (text !== lastError) logLine("update check", e);
    lastError = text;
    return null;
  });
  if (version) setState({ updateReady: version });
}

/** Checks shortly after startup and then periodically; a downloaded update shows in the status bar. */
export async function startUpdateChecks() {
  if (started) return;
  started = true;
  const info = await backend.appInfo().catch(() => null);
  const when = info?.devFeed ? SCHEDULE.devFeed : SCHEDULE.release;
  setTimeout(() => void check(), when.first);
  setInterval(() => void check(), when.every);
}

/** `System.Update`: saves tabs and settings, then applies the update and restarts. */
export async function restartForUpdate() {
  if (!getState().updateReady || !(await mayClose())) return;
  await flushState();
  try {
    await backend.updateRestart();
  } catch (e) {
    setMessage(`更新できませんでした: ${errorText(e)}`);
  }
}
