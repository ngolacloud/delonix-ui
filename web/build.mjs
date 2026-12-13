// Builds the console into `crates/surfaces/api/assets/`, which the binary embeds
// (ADR-0009 D2: one bundle, served by the backend, versioned with it).
//
// esbuild compiles the pinned dxjs TypeScript sources directly — `@dxjs/*` is
// aliased to `.dxjs/packages/<name>/src/index.ts`, so dxjs's own dev
// dependencies are never installed and there is no npm registry in the path.

import { build } from "esbuild";
import { copyFileSync, mkdirSync, readdirSync } from "node:fs";
import { join } from "node:path";

const HERE = new URL(".", import.meta.url).pathname;
const ROOT = join(HERE, "..");
const DXJS = join(ROOT, ".dxjs");
const OUT = join(ROOT, "crates/surfaces/api/assets");

// Every package the pinned checkout offers, aliased by name. Listing the
// directory rather than hard-coding the set means a new dxjs package is
// available without editing this file, and a removed one fails loudly here
// instead of at runtime.
const alias = Object.fromEntries(
  readdirSync(join(DXJS, "packages")).map((p) => [`@dxjs/${p}`, join(DXJS, "packages", p, "src/index.ts")]),
);

mkdirSync(OUT, { recursive: true });

const result = await build({
  entryPoints: [join(HERE, "src/app.ts")],
  outfile: join(OUT, "console.js"),
  bundle: true,
  minify: true,
  format: "esm",
  platform: "browser",
  target: "es2022",
  legalComments: "none",
  alias,
  metafile: true,
});

for (const [src, name] of [
  [join(HERE, "index.html"), "index.html"],
  [join(HERE, "console.css"), "console.css"],
  [join(DXJS, "packages/ui/ui.css"), "ui.css"],
]) {
  copyFileSync(src, join(OUT, name));
}

const bytes = Object.values(result.metafile.outputs)[0].bytes;
console.log(`console.js ${(bytes / 1024).toFixed(1)} KiB → crates/surfaces/api/assets/`);
