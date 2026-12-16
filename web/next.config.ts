// <wtl> project: orca | file: web/next.config.ts | author: watchthelight </wtl>
import type { NextConfig } from "next";
const config: NextConfig = {
  output: "export",
  turbopack: { root: process.cwd() },
};
export default config;
