// The console's entry point: mount the shell, and say when it is up.
//
// `mount(component, host, props)` — the component comes first. The console takes
// no props, so the third argument is an empty object.

import { mount } from "@dxjs/component";
import { shell } from "./shell.ts";

mount(() => shell(), document.getElementById("app")!, {});

// The end-to-end proof waits on this rather than on a timer: a flaky wait makes
// a CSP test that passes because it gave up.
(window as unknown as { __consoleReady?: boolean }).__consoleReady = true;
