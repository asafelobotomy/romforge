import DOMPurify from "dompurify";
import { Marked } from "marked";
import { slug } from "./guides.js";

// A guide's Markdown or HTML as elements to show in romforge's own page.
// Guides come from files and from a wiki anyone may edit, so everything
// is sanitized (DOMPurify): no scripts, styles, forms or frames, and no
// class names, which would be romforge's. Pictures are not loaded: each
// becomes a `data-src` its reader fetches through the core, or not at all.
const marked = new Marked({ gfm: true, async: false });

const CLEAN = {
  USE_PROFILES: { html: true },
  FORBID_TAGS: ["style", "form", "input", "button", "select", "textarea", "option", "dialog", "audio", "video", "source", "track", "picture", "map", "area"],
  FORBID_ATTR: ["style", "class", "srcset", "tabindex", "contenteditable", "autofocus", "popover", "usemap", "background"],
  ALLOW_DATA_ATTR: false,
  // Ids are prefixed ("user-content-"), as on GitHub: none can pass for
  // one of romforge's.
  SANITIZE_NAMED_PROPS: true,
  RETURN_DOM_FRAGMENT: true,
};
const PREFIX = "user-content-";

const ALERTS = { NOTE: "Note", TIP: "Tip", IMPORTANT: "Important", WARNING: "Warning", CAUTION: "Caution" };

// GitHub's alerts: a quote starting "[!WARNING]".
function alerts(root) {
  for (const q of root.querySelectorAll("blockquote")) {
    const first = q.querySelector("p")?.firstChild;
    const kind = first?.nodeType === 3 && first.data.match(/^\s*\[!(\w+)\]\s*/);
    const word = kind && ALERTS[kind[1].toUpperCase()];
    if (!word) continue;
    first.data = first.data.slice(kind[0].length);
    const title = document.createElement("strong");
    title.textContent = `${word}: `;
    first.before(title);
  }
}

// Every heading gets GitHub's anchor; the list is the guide's contents.
function headings(root) {
  const seen = new Map();
  const out = [];
  for (const h of root.querySelectorAll("h1, h2, h3, h4, h5, h6")) {
    const text = h.textContent.trim();
    if (!text) continue;
    const s = slug(text);
    const n = seen.get(s) ?? 0;
    seen.set(s, n + 1);
    h.id ||= PREFIX + (n ? `${s}-${n}` : s);
    out.push({ id: h.id, text, level: Number(h.tagName[1]) });
  }
  return out;
}

// { root: the elements, contents: [{ id, text, level }], pictures: [url] }.
export function draw(text, kind) {
  const root = DOMPurify.sanitize(kind === "markdown" ? marked.parse(text) : text, CLEAN);
  const pictures = new Set();
  for (const img of root.querySelectorAll("img")) {
    const src = img.getAttribute("src") ?? "";
    if (/^data:image\/(png|jpe?g|gif|webp);/i.test(src)) continue;
    img.removeAttribute("src");
    img.dataset.src = src;
    if (/^https?:\/\//i.test(src)) pictures.add(src);
  }
  alerts(root);
  return { root, contents: headings(root), pictures: [...pictures] };
}

// The element a link's anchor ("#walkthrough") means, in `root`.
export function anchored(root, anchor) {
  const find = (id) => root.querySelector(`[id="${CSS.escape(PREFIX + id)}"], [name="${CSS.escape(PREFIX + id)}"]`);
  return find(anchor) ?? find(anchor.toLowerCase());
}
