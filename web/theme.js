// Theme and density, applied before the first paint.
//
// A classic (non-module) script in <head>, so it runs before the body is drawn
// and the page never flashes light before turning dark. It touches the document
// element only, loads nothing, and is served from this origin like everything
// else — `script-src 'self'` covers it, and it is deliberately NOT inline,
// because the policy of ADR-0009 D1 has no nonce and will never have one.
//
// Dark is the default (ADR-0009 D5). The stored choice wins; "system" follows
// prefers-color-scheme so an operator who set their desktop to light gets light.
(function () {
  var root = document.documentElement;
  var theme = "dark";
  var density = "comfortable";
  try {
    var storedTheme = localStorage.getItem("delonix-ui-theme");
    var storedDensity = localStorage.getItem("delonix-ui-density");
    if (storedTheme === "light" || storedTheme === "dark") theme = storedTheme;
    else if (storedTheme === "system")
      theme = window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
    if (storedDensity === "compact" || storedDensity === "comfortable") density = storedDensity;
  } catch (e) {
    // Private mode, or storage refused by policy. The defaults are the answer;
    // failing to read a preference is not a reason to show nothing.
  }
  root.setAttribute("data-theme", theme);
  root.setAttribute("data-density", density);
})();
