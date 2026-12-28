"use strict";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

const HUB = "smithy-hub";
const ABOUT = {
  "pdf-smithy": N("Combine, shrink, redact and read PDFs"),
  "image-smithy": N("Convert, shrink and resize pictures"),
  "shrink-smithy": N("Make videos smaller"),
  "download-smithy": N("Save videos and music from the web"),
  "cut-smithy": N("Cut and join videos without losing quality"),
  "record-smithy": N("Record the screen as video, GIF or picture"),
  "audio-smithy": N("Record and edit sound, turn speech into text"),
  "rename-smithy": N("Rename and sort files, copy photos from cards"),
  "smithy-hub": N("This app"),
};

/** repo → { repo, name, installed, newest, error, percent, waiting, asking } */
const apps = new Map();
let checking = false;
/** Installs wait for each other, and "Update all" adds several. */
let line = Promise.resolve();

const busy = (app) => app.waiting || app.percent !== undefined;
const wantsUpdate = (app) => !!app.installed && !!app.newest?.wanted;

function element(tag, props = {}, ...children) {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
}

function stateOf(app) {
  if (app.error) return [tb(app.error), "error"];
  if (app.percent > 100) return [t("Installing…"), ""];
  if (app.percent !== undefined) return [t("Downloading… {percent} %", { percent: app.percent }), ""];
  if (app.waiting) return [t("Waiting…"), ""];
  if (app.restart) return [t("Installed. Restart to use it."), "new"];
  const version = app.installed && (app.installed.version || "?");
  if (wantsUpdate(app)) return [`${version} → ${app.newest.version}`, "new"];
  if (app.installed) return [app.newest ? t("{version}, up to date", { version }) : version, ""];
  if (app.newest) return [t("{version}, {size} MB", { version: app.newest.version, size: Math.max(1, Math.round(app.newest.size / 1e6)) }), ""];
  if (app.newest === undefined) return [checking ? t("Checking…") : "", ""];
  return [t("Not published yet"), ""];
}

function buttonsOf(app) {
  const button = (text, act, look = "") => element("button", { type: "button", className: `btn ${look}`, onclick: act }, text);
  if (app.percent > 100) return [];
  if (app.percent !== undefined) return [button(t("Cancel"), () => invoke("cancel"))];
  if (app.waiting) return [button(t("Cancel"), () => { app.waiting = false; draw(app); })];
  if (app.restart) return [button(t("Restart"), () => invoke("restart").catch((e) => fail(app, e)), "primary")];
  if (app.goingBack) {
    return [
      button(t("Keep"), () => { app.goingBack = false; draw(app); }),
      button(t("Go back to {version}", { version: app.newest.previous }), () => install(app, app.newest.previous), "danger"),
    ];
  }
  if (app.asking) {
    return [
      button(t("Keep"), () => { app.asking = false; draw(app); }),
      button(t("Remove {name}", { name: app.name }), () => remove(app), "danger"),
    ];
  }
  const found = [];
  if (app.installed && app.repo !== HUB) found.push(button(t("Remove"), () => { app.asking = true; draw(app); }, "quiet"));
  if (app.installed && app.repo !== HUB) found.push(button(t("Open"), () => open(app), wantsUpdate(app) ? "" : "primary"));
  if (wantsUpdate(app)) found.push(button(t("Update"), () => install(app), "primary"));
  if (!app.installed && app.newest) found.push(button(t("Install"), () => install(app), "primary"));
  return found;
}

/** What is new, in the language of the page if there is a text in it. */
const newsOf = (app) => (language === "de" && app.newest?.news.de.length ? app.newest.news.de : app.newest?.news.en) ?? [];

/** Small buttons below the state: what is new, and back to the version before. */
function linksOf(app) {
  if (busy(app) || app.restart || app.asking || app.goingBack) return [];
  const link = (text, act, more) => element("button", { type: "button", className: "link", onclick: act, ...more }, text);
  const found = [];
  if (newsOf(app).length) {
    found.push(link(t("What's new in {version}", { version: app.newest.version }), () => { app.reading = !app.reading; draw(app); }, { ariaExpanded: String(!!app.reading) }));
  }
  if (app.installed && app.newest?.previous) {
    found.push(link(t("Go back to {version}", { version: app.newest.previous }), () => { app.goingBack = true; draw(app); }));
  }
  return found;
}

/** Draws one row, and keeps the keyboard where it was. */
function draw(app) {
  const [state, look] = stateOf(app);
  const row = element("li", { className: "app" },
    element("img", { src: `icons/${app.repo}.svg`, alt: "" }),
    element("div", {},
      element("h2", {}, app.name),
      element("p", { className: "what" }, t(ABOUT[app.repo])),
      element("p", { className: `state ${look}` }, state),
      element("div", { className: "links" }, ...linksOf(app))),
    element("div", { className: "buttons" }, ...buttonsOf(app)));
  if (app.reading && newsOf(app).length) row.append(element("ul", { className: "news" }, ...newsOf(app).map((line) => element("li", {}, line))));
  if (app.percent !== undefined) row.append(element("progress", { max: 100, value: Math.min(app.percent, 100) }));
  const focused = app.row?.contains(document.activeElement);
  if (app.row) app.row.replaceWith(row);
  else $("list").append(row);
  app.row = row;
  if (focused) row.querySelector("button")?.focus();
  drawTop();
}

function drawTop() {
  const waiting = [...apps.values()].filter((a) => wantsUpdate(a) && !busy(a) && !a.restart);
  $("all").hidden = waiting.length < 2;
  $("all").textContent = t("Update all ({n})", { n: waiting.length });
  $("check").disabled = checking;
}

function fail(app, error) {
  const message = error?.message ?? String(error);
  app.error = message === "Cancelled" ? undefined : message;
  draw(app);
}

async function refresh() {
  for (const found of await invoke("list_apps")) {
    const app = apps.get(found.repo) ?? {};
    if (!apps.has(found.repo)) apps.set(found.repo, app);
    Object.assign(app, found);
    if (app.installed === null) app.asking = false;
    draw(app);
  }
}

async function lookUp(app) {
  app.newest = await invoke("newest", { repo: app.repo });
  draw(app);
}

async function check() {
  if (checking) return;
  checking = true;
  $("notice").hidden = true;
  try {
    await refresh();
    const results = await Promise.allSettled([...apps.values()].map(lookUp));
    const failed = results.find((r) => r.status === "rejected");
    if (failed) throw failed.reason;
  } catch (e) {
    $("notice").textContent = tb(e?.message ?? e);
    $("notice").hidden = false;
  }
  checking = false;
  apps.forEach(draw);
  drawTop();
}

/** Installs `version`, or the newest one. */
function install(app, version) {
  if (busy(app)) return line;
  Object.assign(app, { waiting: true, error: undefined, asking: false, goingBack: false });
  draw(app);
  line = line.then(async () => {
    if (!app.waiting) return; // cancelled while it waited
    Object.assign(app, { waiting: false, percent: 0 });
    draw(app);
    try {
      await invoke("install", { repo: app.repo, version });
      app.restart = app.repo === HUB;
      app.percent = undefined;
      await refresh();
      await lookUp(app);
    } catch (e) {
      app.percent = undefined;
      fail(app, e);
    }
  });
  return line;
}

async function open(app) {
  app.error = undefined;
  try {
    await invoke("open_app", { repo: app.repo });
    draw(app);
  } catch (e) {
    fail(app, e);
    await refresh();
  }
}

async function remove(app) {
  Object.assign(app, { asking: false, error: undefined });
  try {
    await invoke("remove_app", { repo: app.repo });
    await refresh();
    await lookUp(app);
  } catch (e) {
    fail(app, e);
  }
}

$("language").value = window.SMITHY_LANGUAGE || "auto";
$("language").onchange = async () => {
  const wanted = $("language").value;
  try {
    await invoke("set_language", { language: wanted });
    languageIs(wanted === "auto" ? "" : wanted);
  } catch (e) {
    $("language").value = window.SMITHY_LANGUAGE || "auto";
    $("notice").textContent = tb(e?.message ?? e);
    $("notice").hidden = false;
  }
};
$("check").onclick = check;
$("all").onclick = () => {
  // This app last: on Windows it closes for its own update.
  const wanted = [...apps.values()].filter((a) => wantsUpdate(a) && !busy(a) && !a.restart);
  wanted.sort((a, b) => (a.repo === HUB) - (b.repo === HUB)).forEach((a) => install(a));
};
listen("progress", ({ payload }) => {
  const app = apps.get(payload.repo);
  if (app?.percent === undefined) return;
  app.percent = payload.percent;
  draw(app);
});
// ---- files dropped on the window

const openWith = $("open-with");

async function offer(files) {
  if (!files.length) return;
  if (files.length === 1 && /\.json$/i.test(files[0])) {
    settingsStep(async () => askRestore(await invoke("look_at_backup", { path: files[0] })));
    return;
  }
  const found = await invoke("targets", { files });
  const name = files[0].split(/[\\/]/).pop();
  $("open-with-files").textContent = files.length === 1 ? name : t("{name} and {n} more", { name, n: files.length - 1 });
  $("open-with-apps").replaceChildren(...(found.length ? found.map((app) => element("button", {
    type: "button", className: "choice", onclick: () => send(app, files),
  }, element("img", { src: `icons/${app.repo}.svg`, alt: "" }), app.name))
    : [element("p", {}, t("No installed app opens this. A new app is offered here once it has been opened."))]));
  if (!openWith.open) openWith.showModal();
}

async function send(app, files) {
  try {
    await invoke("send_files", { repo: app.repo, files });
    openWith.close();
  } catch (e) {
    $("open-with-apps").replaceChildren(element("p", { className: "state error" }, tb(e?.message ?? e)));
  }
}

window.__TAURI__.webview.getCurrentWebview().onDragDropEvent(({ payload }) => {
  if (payload.type === "enter") $("drop").hidden = false;
  else if (payload.type !== "over") $("drop").hidden = true;
  if (payload.type === "drop") offer(payload.paths);
});

// ---- settings of all apps in a file

const settings = $("settings");
const SYSTEMS = { macos: "macOS", windows: "Windows", linux: "Linux" };

function showSettings(heading, body, actions) {
  $("settings-heading").textContent = heading;
  $("settings-body").replaceChildren(...body);
  $("settings-actions").replaceChildren(...actions.map(([text, act, look = ""]) => element("button", { type: "button", className: `btn ${look}`, onclick: act }, text)));
  if (!settings.open) settings.showModal();
}

/** One step at a time; what goes wrong is shown where the user is looking. */
async function settingsStep(work) {
  const buttons = [$("backup"), $("restore"), ...$("settings-actions").children];
  buttons.forEach((b) => { b.disabled = true; });
  $("settings-error").hidden = true;
  settings.querySelector(".error")?.remove();
  try {
    await work();
  } catch (e) {
    const text = tb(e?.message ?? e);
    if (settings.open) $("settings-body").append(element("p", { className: "state error", role: "alert" }, text));
    else Object.assign($("settings-error"), { textContent: text, hidden: false });
  }
  buttons.forEach((b) => { b.disabled = false; });
}

function backUp() {
  const day = new Date().toLocaleDateString("sv"); // 2026-12-28
  return settingsStep(async () => {
    const texts = { title: t("Back up settings"), kind: t("Settings backup") };
    const saved = await invoke("save_backup", { texts, name: `${t("Smithy settings")} ${day}.json`, created: day });
    if (!saved) return;
    const path = element("button", { type: "button", className: "link path", title: t("Show the file"), onclick: () => settingsStep(() => invoke("show_backup")) }, saved.path);
    showSettings(t("Settings saved"), [
      path,
      element("p", {}, t("Apps in it: {names}", { names: saved.apps.join(", ") })),
      element("p", { className: "about" }, t("Not in it: logins, proxy, extra options for downloads, cameras and microphones, signatures, followed accounts and lists of files. Download Smithy saves followed accounts itself.")),
    ], [[t("Close"), () => settings.close()]]);
  });
}

function askRestore(found) {
  const from = [found.created, SYSTEMS[found.system] ?? found.system].filter(Boolean).join(", ");
  const picks = found.apps.map((app) => {
    const input = element("input", { type: "checkbox", checked: true, value: app.repo });
    return [input, element("label", { className: "pick" }, input, element("img", { src: `icons/${app.repo}.svg`, alt: "" }), app.installed ? app.name : t("{name} (not installed yet)", { name: app.name }))];
  });
  const chosen = () => picks.map(([input]) => input).filter((i) => i.checked).map((i) => i.value);
  showSettings(t("Restore settings"), [
    element("p", { className: "about" }, from),
    element("div", { className: "picks" }, ...picks.map(([, label]) => label)),
    element("p", { className: "about" }, t("Replaces the present settings and saved presets of these apps. The apps must be closed.")),
  ], [
    [t("Cancel"), () => settings.close()],
    [t("Restore"), () => settingsStep(async () => restored(await invoke("restore_backup", { repos: chosen() }))), "primary"],
  ]);
  const go = $("settings-actions").lastChild;
  $("settings-body").onchange = () => { go.disabled = !chosen().length; };
}

function restored({ apps: names, notes, language: all }) {
  languageIs(all);
  const lines = notes.map(({ name, what, value }) => (what === "encoder"
    ? t("{name}: the video encoder {value} belongs to the other computer", { name, value })
    : t("{name}: {value} was not found here", { name, value: value.replace(/^\{\w+\}\//, "") })));
  const body = [element("p", {}, t("Ready at the next start of: {names}", { names: names.join(", ") }))];
  if (lines.length) body.push(element("p", { className: "about" }, t("Not taken over:")), element("ul", { className: "notes" }, ...lines.map((l) => element("li", {}, l))));
  showSettings(t("Settings restored"), body, [
    [t("Undo"), () => settingsStep(async () => { languageIs(await invoke("undo_restore")); settings.close(); })],
    [t("Close"), () => settings.close(), "primary"],
  ]);
}

/** Shows the language of all apps, which a backup may have changed. */
function languageIs(chosen) {
  window.SMITHY_LANGUAGE = chosen ?? "";
  $("language").value = chosen || "auto";
  setLanguage("auto");
  apps.forEach(draw);
}

$("backup").onclick = backUp;
$("restore").onclick = () => settingsStep(async () => {
  const found = await invoke("choose_backup", { texts: { title: t("Restore settings"), kind: t("Settings backup") } });
  if (found) askRestore(found);
});

// Apps may have been opened, moved or removed meanwhile.
let last = Date.now();
window.addEventListener("focus", () => {
  if ([...apps.values()].some(busy)) return;
  if (Date.now() - last > 3600e3) { last = Date.now(); check(); } else refresh().catch(() => {});
});
check();
