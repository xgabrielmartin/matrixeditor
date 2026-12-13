// extension.js: the Digital Rain background (and Rainbow Rain) for VS Code
// (also VSCodium and Cursor).
//
// Copyright (c) 2026 Helsing. MIT license (see LICENSE.txt).
//
// WHAT THIS NEEDS TO WORK
//
//   * VS Code 1.80 or newer (tested on 1.147), VSCodium or Cursor, installed
//     where your user account can write to the app's own files (see
//     "Why it changes VS Code's files" below).
//   * This folder installed as an extension, with the JavaScript core
//     (bgcore.js, from ports/js/) copied in next to it. install.sh in this
//     folder does that.
//   * A font with the half-width katakana for the rain (VS Code falls back
//     to one on most systems; on Linux install fonts-noto-cjk or similar).
//   * Nothing else: no npm packages, no build step. Plain JavaScript.
//
// WHY IT CHANGES VS CODE'S FILES
//
// An extension cannot draw under the editor's text: extensions run in a
// separate process and only reach the editor through its API, which has
// decorations but no background layer. So, like the other background
// extensions, this one adds a script to VS Code's window page
// (out/vs/code/electron-browser/workbench/workbench.html, inside the app):
// the "Digital Rain: Install into VS Code" command copies backdrop.js and
// bgcore.js next to that page and adds two <script> tags for them. The
// page's original is kept as workbench.html.digitalrain-orig, and
// "Digital Rain: Remove from VS Code" puts it back.
//
// Because the page no longer matches the checksum VS Code shipped with,
// VS Code then says "Your Code installation appears to be corrupt". Nothing
// is broken; pick "Don't Show Again". After a VS Code update the page is
// new again and the rain is gone: run the install command again (the
// extension offers to when it starts).
//
// SETTINGS (Settings, search "digital rain", or settings.json)
//
//   "digitalRain.color": "on"       "on" (green), "rainbow" (Rainbow Rain),
//                                   any "#RRGGBB", or "off"
//   "digitalRain.speed": 3          1..10
//   "digitalRain.intensity": 10     1..10
//   "digitalRain.background": ""    a colour (#RRGGBB) for the trails to fade
//                                   into; empty uses the theme's editor
//                                   background
//
// Changes show within 2 seconds, no reload needed: the extension writes them
// to digitalrain-settings.json next to the page, which backdrop.js reads.

"use strict";
const vscode = require("vscode");
const fs = require("fs");
const path = require("path");

const TAG_START = "<!-- digitalrain-background -->";
const TAG_END = "<!-- /digitalrain-background -->";
const BLOCK =
  `${TAG_START}<script src="./digitalrain-bgcore.js"></script>` +
  `<script src="./digitalrain-background.js"></script>${TAG_END}`;
const BACKUP = "workbench.html.digitalrain-orig";

// The folder of VS Code's window page, in this version of VS Code.
function pageDir() {
  for (const host of ["electron-browser", "electron-sandbox"]) {
    for (const name of ["workbench.html", "workbench.esm.html"]) {
      const dir = path.join(vscode.env.appRoot, "out", "vs", "code", host, "workbench");
      if (fs.existsSync(path.join(dir, name))) return { dir, page: path.join(dir, name) };
    }
  }
  return null;
}

function installed() {
  const where = pageDir();
  return !!where && fs.readFileSync(where.page, "utf8").includes(TAG_START);
}

function settings() {
  const c = vscode.workspace.getConfiguration("digitalRain");
  return {
    color: c.get("color", "off"),
    speed: c.get("speed", 3),
    intensity: c.get("intensity", 10),
    background: c.get("background", ""),
  };
}

function isOn() {
  const c = String(settings().color).trim().toLowerCase();
  return c !== "" && c !== "off";
}

function writeSettings() {
  const where = pageDir();
  if (where && installed()) {
    fs.writeFileSync(path.join(where.dir, "digitalrain-settings.json"), JSON.stringify(settings()));
  }
}

function explain(err) {
  if (err && (err.code === "EACCES" || err.code === "EPERM")) {
    const dir = path.dirname(path.dirname(path.dirname(path.dirname(pageDir().dir))));
    return process.platform === "darwin"
      ? "macOS did not let VS Code change its own files. Open System Settings, Privacy & Security, " +
        "App Management, turn on Visual Studio Code, then run this command again."
      : `Your account cannot write to ${dir}. Make it yours once (sudo chown -R "$USER" "${dir}") ` +
        "or use VS Code's .tar.gz download, unpacked in your home folder, then run this command again.";
  }
  return String(err && err.message ? err.message : err);
}

async function install(context) {
  const where = pageDir();
  if (!where) {
    vscode.window.showErrorMessage("Digital Rain: could not find VS Code's window page (workbench.html).");
    return;
  }
  try {
    let html = fs.readFileSync(where.page, "utf8");
    const backup = path.join(where.dir, BACKUP);
    // Keep the page as it shipped (only one <script>: VS Code's own).
    if (!fs.existsSync(backup) && (html.match(/<script/g) || []).length === 1) fs.writeFileSync(backup, html);
    const own = context.extensionPath;
    fs.copyFileSync(path.join(own, "bgcore.js"), path.join(where.dir, "digitalrain-bgcore.js"));
    fs.copyFileSync(path.join(own, "backdrop.js"), path.join(where.dir, "digitalrain-background.js"));
    if (!html.includes(TAG_START)) {
      html = html.replace(/<\/html>\s*$/, `${BLOCK}\n</html>\n`);
      if (!html.includes(TAG_START)) throw new Error("workbench.html has an unexpected shape");
      fs.writeFileSync(where.page, html);
    }
    writeSettings();
  } catch (err) {
    vscode.window.showErrorMessage(`Digital Rain: ${explain(err)}`);
    return;
  }
  if (!isOn()) await vscode.workspace.getConfiguration("digitalRain").update("color", "on", true);
  const pick = await vscode.window.showInformationMessage(
    "Digital Rain is installed. Reload the window to see it. VS Code will then say its installation " +
      "is corrupt, because its page changed: choose \"Don't Show Again\".",
    "Reload Window");
  if (pick) vscode.commands.executeCommand("workbench.action.reloadWindow");
}

async function remove() {
  const where = pageDir();
  if (!where) return;
  try {
    let html = fs.readFileSync(where.page, "utf8");
    const a = html.indexOf(TAG_START), b = html.indexOf(TAG_END);
    if (a >= 0 && b > a) html = html.slice(0, a) + html.slice(b + TAG_END.length).replace(/^\n/, "");
    const backup = path.join(where.dir, BACKUP);
    // Back to the page exactly as shipped, if nothing else was added to it.
    if (fs.existsSync(backup) && (html.match(/<script/g) || []).length === 1) {
      fs.copyFileSync(backup, where.page);
      fs.unlinkSync(backup);
    } else {
      fs.writeFileSync(where.page, html);
    }
    for (const f of ["digitalrain-bgcore.js", "digitalrain-background.js", "digitalrain-settings.json"]) {
      fs.rmSync(path.join(where.dir, f), { force: true });
    }
  } catch (err) {
    vscode.window.showErrorMessage(`Digital Rain: ${explain(err)}`);
    return;
  }
  // Off, so it does not offer to install itself again.
  await vscode.workspace.getConfiguration("digitalRain").update("color", "off", true);
  const pick = await vscode.window.showInformationMessage(
    "Digital Rain is removed from VS Code. Reload the window to finish.", "Reload Window");
  if (pick) vscode.commands.executeCommand("workbench.action.reloadWindow");
}

function activate(context) {
  context.subscriptions.push(
    vscode.commands.registerCommand("digitalRain.install", () => install(context)),
    vscode.commands.registerCommand("digitalRain.remove", remove),
    vscode.workspace.onDidChangeConfiguration((e) => {
      if (!e.affectsConfiguration("digitalRain")) return;
      try { writeSettings(); } catch (err) { /* shown on the next install */ }
      if (isOn() && !installed()) offerInstall(context);
    }));
  try { writeSettings(); } catch (err) { /* shown on the next install */ }
  if (isOn() && !installed()) offerInstall(context);
}

let offered = false;
async function offerInstall(context) {
  if (offered) return;
  offered = true;
  const pick = await vscode.window.showInformationMessage(
    "Digital Rain needs to add itself to VS Code's window page (again after a VS Code update).",
    "Install into VS Code");
  offered = false;
  if (pick) install(context);
}

function deactivate() {}

module.exports = { activate, deactivate };
