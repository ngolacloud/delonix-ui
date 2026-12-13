// Fetches dxjs at a pinned revision into `.dxjs/` (gitignored).
//
// dxjs is not on npm, and npm cannot install one package out of a monorepo from
// git. The options were: commit tarballs, vendor built bundles, or pin a commit
// and build from source. Pinning is what this repo already does for Seiva
// (ADR-0002, a git `rev`), so the console does the same and the two halves of
// the product are pinned the same way.
//
// Nothing here runs dxjs's own build: esbuild compiles its TypeScript sources
// directly, so dxjs's dev dependencies are never installed.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const ROOT = new URL("..", import.meta.url).pathname;
const REPO = "https://github.com/ngolacloud/dxjs";
// Pinned, not a branch: a framework that moves under a build is a build nobody
// can reproduce. Raise it deliberately, in its own commit, with the console's
// tests as the evidence.
const REV = "70b377672b988276635b40078369eacf7423746b";
const DIR = join(ROOT, ".dxjs");
const STAMP = join(DIR, ".rev");

function sh(cmd, args, cwd) {
  return execFileSync(cmd, args, { cwd, stdio: ["ignore", "pipe", "inherit"] })
    .toString()
    .trim();
}

if (existsSync(STAMP) && readFileSync(STAMP, "utf8").trim() === REV) {
  console.log(`dxjs ${REV.slice(0, 8)} already present`);
  process.exit(0);
}

mkdirSync(DIR, { recursive: true });
if (!existsSync(join(DIR, ".git"))) {
  sh("git", ["init", "-q"], DIR);
  sh("git", ["remote", "add", "origin", REPO], DIR);
}
// A shallow fetch of exactly one commit: the history is not wanted and the
// download is a few hundred kilobytes.
sh("git", ["fetch", "-q", "--depth", "1", "origin", REV], DIR);
sh("git", ["checkout", "-q", "--detach", "FETCH_HEAD"], DIR);

const head = sh("git", ["rev-parse", "HEAD"], DIR);
if (head !== REV) {
  console.error(`fetch-dxjs: expected ${REV}, got ${head}`);
  process.exit(1);
}
writeFileSync(STAMP, `${REV}\n`);
console.log(`dxjs ${REV.slice(0, 8)} fetched`);
