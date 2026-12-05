import { getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { isTauriRuntime } from "./api";

export interface AppUpdateInfo {
  version: string;
  currentVersion: string;
  body: string | null;
  date: string | null;
  raw: Update;
}

export async function getAppVersion(): Promise<string> {
  if (!isTauriRuntime()) return "0.1.0";
  try {
    return await getVersion();
  } catch {
    return "0.1.0";
  }
}

export async function checkForAppUpdate(): Promise<AppUpdateInfo | null> {
  if (!isTauriRuntime()) return null;
  const update = await check();
  if (!update) return null;
  return {
    version: update.version,
    currentVersion: update.currentVersion,
    body: update.body ?? null,
    date: update.date ?? null,
    raw: update,
  };
}

export async function installAppUpdate(
  info: AppUpdateInfo,
  onProgress?: (percent: number | null, phase: "downloading" | "installing") => void
): Promise<void> {
  if (!isTauriRuntime()) return;

  let downloaded = 0;
  let contentLength = 0;

  onProgress?.(null, "downloading");

  await info.raw.downloadAndInstall((event) => {
    switch (event.event) {
      case "Started":
        contentLength = event.data.contentLength ?? 0;
        downloaded = 0;
        onProgress?.(contentLength > 0 ? 0 : null, "downloading");
        break;
      case "Progress":
        downloaded += event.data.chunkLength;
        if (contentLength > 0) {
          const pct = Math.min(100, Math.round((downloaded / contentLength) * 100));
          onProgress?.(pct, "downloading");
        } else {
          onProgress?.(null, "downloading");
        }
        break;
      case "Finished":
        onProgress?.(100, "installing");
        break;
    }
  });

  onProgress?.(100, "installing");
  await relaunch();
}
