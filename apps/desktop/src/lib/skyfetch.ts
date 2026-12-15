// <wtl> project: orca | file: apps/desktop/src/lib/skyfetch.ts | author: watchthelight </wtl>
// The night sky's finer map (docs/design/milky-way.md), which does not ship in the program. The
// shell makes sure of it right after launch, for the largest display, and keeps it on disk
// (src-tauri/src/skymap.rs); the page's own browser reaches no other computer. The page checks
// the bytes again before they go to the GPU.

import { readTileFile } from "./skytiles";
import { skyMap } from "./shell";

/** SHA-256 of each file by its level, from scripts/sky/milkyway.py's output. The shell holds the
 * same. */
export const SKY_FILES: Readonly<Record<number, string>> = {
  8192: "e1fe8377222da4bf4b431312839833aa9a58eaf0f3e51d135a003be82bb91f48",
  16384: "78d1ab1f275df4b529285ff7e8709e13e974d6bf3262d1da3eed717b7017b583",
};

export async function sha256Hex(buffer: ArrayBuffer): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", buffer));
  return Array.from(digest, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** The finer map, or null where no display needs one. Rejects if it cannot be had or is not the
 * file it should be; the sky then stays at the map that ships. */
export async function heldSkyMap(
  get: () => Promise<ArrayBuffer> = skyMap,
): Promise<{ level: number; buffer: ArrayBuffer } | null> {
  const buffer = await get();
  if (buffer.byteLength === 0) return null;
  const level = readTileFile(buffer).width;
  const sha256 = SKY_FILES[level];
  if (sha256 === undefined || (await sha256Hex(buffer)) !== sha256) {
    throw new Error(`sky map of ${level}: not the file it should be`);
  }
  return { level, buffer };
}
