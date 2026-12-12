// <wtl> project: orca | file: apps/desktop/src/lib/info.ts | author: watchthelight </wtl>
// Facts about the running build, as the shell's `app_info` command reports them.
import { parseSnapshot, type Snapshot } from "./startup";

export interface AppInfo {
  name: string;
  version: string;
  debug_build: boolean;
  /** Name of the session protocol this build speaks, with its major version. */
  protocol: string;
  protocol_minor: number;
  /** Version of the WebView2 runtime, or null when the shell could not read it. */
  webview: string | null;
  startup: Snapshot;
}

/** The part of it that describes the build, which is what the settings screen lists. */
export type BuildFacts = Omit<AppInfo, "startup">;

export function parseAppInfo(value: unknown): AppInfo | null {
  if (typeof value !== "object" || value === null) return null;
  const { name, version, debug_build, protocol, protocol_minor, webview, startup } = value as Record<
    string,
    unknown
  >;
  if (typeof name !== "string" || typeof version !== "string") return null;
  if (typeof debug_build !== "boolean" || typeof protocol !== "string") return null;
  if (typeof protocol_minor !== "number" || !Number.isSafeInteger(protocol_minor)) return null;
  if (webview !== null && typeof webview !== "string") return null;
  const snapshot = parseSnapshot(startup);
  if (snapshot === null) return null;
  return { name, version, debug_build, protocol, protocol_minor, webview, startup: snapshot };
}
