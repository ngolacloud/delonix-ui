// Builds the console into `crates/surfaces/api/assets/`, which the binary embeds
// (ADR-0009 D2: one bundle, served by the backend, versioned with it).
//
// esbuild compiles the pinned dxjs TypeScript sources directly — `@dxjs/*` is
// aliased to `.dxjs/packages/<name>/src/index.ts`, so dxjs's own dev
// dependencies are never installed and there is no npm registry in the path.

import { build } from "esbuild";
import { copyFileSync, mkdirSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";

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

// Everything the page asks for, by the path it asks for it at. The server's own
// asset table is a closed list (crates/surfaces/api/src/console.rs): a file
// copied here and not declared there is not served, which is deliberate — it
// fails at the test, not at a user's browser.
const COPY = [
  [join(HERE, "index.html"), "index.html"],
  [join(HERE, "theme.js"), "theme.js"],
  [join(HERE, "styles/tokens.css"), "tokens.css"],
  [join(HERE, "styles/fonts.css"), "fonts.css"],
  [join(HERE, "styles/kit.css"), "kit.css"],
  [join(HERE, "styles/console.css"), "console.css"],
  [join(DXJS, "packages/ui/ui.css"), "ui.css"],
  [join(HERE, "fonts/ibm-plex-sans-latin.woff2"), "fonts/ibm-plex-sans-latin.woff2"],
  [join(HERE, "fonts/ibm-plex-mono-latin-400.woff2"), "fonts/ibm-plex-mono-latin-400.woff2"],
  [join(HERE, "fonts/ibm-plex-mono-latin-500.woff2"), "fonts/ibm-plex-mono-latin-500.woff2"],
];

for (const [src, name] of COPY) {
  mkdirSync(dirname(join(OUT, name)), { recursive: true });
  copyFileSync(src, join(OUT, name));
}

const bytes = Object.values(result.metafile.outputs)[0].bytes;
console.log(
  `console.js ${(bytes / 1024).toFixed(1)} KiB + ${COPY.length} ficheiros → crates/surfaces/api/assets/`,
);
