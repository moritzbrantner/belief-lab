import path from "node:path";
import type { NextConfig } from "next";

const nextConfig: NextConfig = {
  output: "export",
  trailingSlash: true,
  basePath: "/belief-lab",
  // Both are used from source, which needs no build when they are installed.
  transpilePackages: ["@moritzbrantner/charts", "@moritzbrantner/tables"],
  images: { unoptimized: true },
  // The committed scenario corpus lives beside the Rust crate that replays it.
  turbopack: { root: path.join(import.meta.dirname, "..") },
};

export default nextConfig;
