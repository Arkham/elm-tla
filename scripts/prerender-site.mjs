#!/usr/bin/env node
// Bakes the initial Elm view into site/dist/index.html so crawlers and agents
// that don't run JavaScript still see the page. Elm only touches a handful of
// DOM APIs during its synchronous first render, so a tiny shim stands in for a
// headless browser and keeps the build dependency-free for npm and Nix alike.
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const dist = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  "../site/dist",
);
const mount = '<div id="app"></div>';
const voidTags = new Set([
  "area",
  "base",
  "br",
  "col",
  "embed",
  "hr",
  "img",
  "input",
  "link",
  "meta",
  "source",
  "track",
  "wbr",
]);

const escapeText = (s) =>
  s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
const escapeAttr = (s) => s.replaceAll("&", "&amp;").replaceAll('"', "&quot;");
const kebab = (s) => s.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
const propAttr = { className: "class", htmlFor: "for" };

// Only what Elm's synchronous first render touches; anything more fails the build loudly.
class Text {
  constructor(data) {
    this.data = data;
  }

  get outerHTML() {
    return escapeText(this.data);
  }
}

// Elm writes properties (className, id, href, ...) straight onto the node, so
// everything except those lives in private fields to keep Object.entries clean.
class Element {
  #tag;
  #attrs = new Map();
  #style = {};
  #children = [];

  constructor(tag) {
    this.#tag = tag;
  }

  get nodeType() {
    return 1;
  }

  get tagName() {
    return this.#tag;
  }

  get style() {
    return this.#style;
  }

  get attributes() {
    return [...this.#attrs].map(([name, value]) => ({ name, value }));
  }

  get childNodes() {
    return this.#children;
  }

  appendChild(child) {
    return this.insertBefore(child, null);
  }

  insertBefore(child, ref) {
    const at = ref ? this.#children.indexOf(ref) : -1;
    if (at === -1) this.#children.push(child);
    else this.#children.splice(at, 0, child);
    return child;
  }

  setAttribute(name, value) {
    this.#attrs.set(name, String(value));
  }

  addEventListener() {}

  get outerHTML() {
    const attrs = new Map(this.#attrs);
    for (const [key, value] of Object.entries(this)) {
      if (key.startsWith("elm") || value === false || value == null) continue;
      attrs.set(
        propAttr[key] ?? key.toLowerCase(),
        value === true ? "" : String(value),
      );
    }
    const style = Object.entries(this.#style)
      .filter(([, value]) => value !== "")
      .map(([key, value]) => `${kebab(key)}: ${value}`)
      .join("; ");
    if (style) attrs.set("style", style);

    const open = [
      this.#tag,
      ...[...attrs].map(([k, v]) => `${k}="${escapeAttr(v)}"`),
    ].join(" ");
    if (voidTags.has(this.#tag)) return `<${open}>`;
    const inner = this.childNodes.map((child) => child.outerHTML).join("");
    return `<${open}>${inner}</${this.#tag}>`;
  }
}

const document = {
  createElement: (tag) => new Element(tag),
  createElementNS: (_ns, tag) => new Element(tag),
  createTextNode: (data) => new Text(data),
};
// Timers never fire, so the snapshot is exactly the model returned by init.
const context = vm.createContext({ document, setTimeout: () => {} });
vm.runInContext(fs.readFileSync(path.join(dist, "site.js"), "utf8"), context);

const host = new Element("div");
const node = host.appendChild(new Element("div"));
context.Elm.Site.init({
  node,
  flags: { quoteUrl: "", reducedMotion: false },
});
const rendered = host.childNodes.map((child) => child.outerHTML).join("");

const indexPath = path.join(dist, "index.html");
const index = fs.readFileSync(indexPath, "utf8");
if (index.split(mount).length !== 2) {
  console.error(`prerender: expected exactly one ${mount} in ${indexPath}`);
  process.exit(1);
}
fs.writeFileSync(
  indexPath,
  index.replace(mount, () => `<div id="app">${rendered}</div>`),
);
console.log(
  `prerender: wrote ${rendered.length} bytes of HTML into ${indexPath}`,
);
