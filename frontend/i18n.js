"use strict";

// Texts in the user's language. The English text is the key, de.js has the
// German ones, and what is missing there stays English. `cargo test` checks
// that every text used has an entry (src-tauri/src/language_tests.rs), so keys
// must be written out: t("…"), N("…") for a text translated later, or in the
// page itself. "Text|note" tells apart what is one word in English only.

const DICTIONARIES = { de: new Map(Object.entries(DE)) };
let language = "en";

/** Marks a text that is passed to t() elsewhere. */
const N = (text) => text;

/** The text in the user's language, with {name} filled in from `values`. */
function t(key, values = {}) {
  const text = DICTIONARIES[language]?.get(key) ?? key.replace(/\|\w+$/, "");
  return text.replace(/\{(\w+)\}/g, (all, name) => values[name] ?? all);
}

/** One of two texts by number, which is {n} in both. */
const tn = (n, one, many, values) => t(n === 1 ? one : many, { n, ...values });

// ---- the page

const pageTexts = []; // [set, English text]

function collectTexts(root) {
  const words = /\p{L}/u;
  const tidy = (s) => s.trim().replace(/\s+/g, " ");
  const add = (text, set) => { if (words.test(text)) pageTexts.push([set, tidy(text)]); };
  const visit = (node) => {
    if (node.nodeType === Node.TEXT_NODE) {
      const [, before, after] = /^(\s*)[^]*?(\s*)$/.exec(node.data);
      return add(node.data, (text) => { node.data = before + text + after; });
    }
    if (node.nodeType === Node.ELEMENT_NODE) {
      for (const name of ["title", "placeholder", "aria-label"]) {
        if (node.hasAttribute(name)) add(node.getAttribute(name), (text) => node.setAttribute(name, text));
      }
      // Sentences with markup inside are translated as a whole.
      if (node.dataset.html !== undefined) return add(node.innerHTML, (html) => { node.innerHTML = html; });
      if (["SCRIPT", "CODE"].includes(node.tagName)) return undefined;
    }
    return (node.content || node).childNodes.forEach(visit);
  };
  visit(root);
}

/** `wanted`: "auto" follows Smithy Hub, then the system, else "en" or "de". */
function setLanguage(wanted) {
  const system = (window.SMITHY_LANGUAGE || navigator.languages?.[0] || navigator.language || "").toLowerCase();
  language = wanted === "de" || (wanted !== "en" && /^de\b/.test(system)) ? "de" : "en";
  document.documentElement.lang = language;
  for (const [set, key] of pageTexts) set(t(key));
}

// ---- messages from the backend

const escaped = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
/** What some names stand for; others may be any text. */
const PARTS = { code: "(-?\\d+)" };
/** Parts of a message that are messages themselves. */
const NESTED = new Set();
let patterns = [];
let patternsFor = "en";

/** Every entry with {names} as an expression, those with the most text first. */
function messagePatterns() {
  if (patternsFor === language) return patterns;
  patternsFor = language;
  const fixed = (key) => key.replace(/\{\w+\}/g, "").length;
  const expression = (key) => key.split(/\{(\w+)\}/)
    .map((part, i) => (i % 2 ? PARTS[part] ?? "([^]+?)" : escaped(part))).join("");
  patterns = [...(DICTIONARIES[language]?.keys() ?? [])]
    .filter((key) => /\{\w+\}/.test(key) && fixed(key) > 3)
    .sort((a, b) => fixed(b) - fixed(a))
    .map((key) => ({
      key,
      names: [...key.matchAll(/\{(\w+)\}/g)].map((m) => m[1]),
      expression: new RegExp(`^${expression(key)}$`),
    }));
  return patterns;
}

function translateWhole(text) {
  if (DICTIONARIES[language]?.has(text)) return t(text);
  for (const { key, names, expression } of messagePatterns()) {
    const m = expression.exec(text);
    if (m) return t(key, Object.fromEntries(names.map((name, i) => [name, NESTED.has(name) ? tb(m[i + 1]) : m[i + 1]])));
  }
  return null;
}

/** A message from the backend. Several may follow each other, also after one
 *  from yt-dlp; what is not known stays as it is. */
function tb(message) {
  const text = String(message ?? "");
  const sentences = text.split(/(?<=\.)(?= )/);
  let out = "";
  for (let from = 0; from < sentences.length;) {
    let to = sentences.length;
    let found = null;
    let part = "";
    for (; to > from; to--) {
      part = sentences.slice(from, to).join("");
      found = translateWhole(part.trim());
      if (found !== null) break;
    }
    if (found === null) out += sentences[from++];
    else {
      out += /^\s*/.exec(part)[0] + found;
      from = to;
    }
  }
  return out;
}

collectTexts(document.body);
setLanguage("auto");
