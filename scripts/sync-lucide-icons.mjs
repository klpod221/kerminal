#!/usr/bin/env node
// Copyright (C) 2026 Bùi Thanh Xuân (klpod221)
// SPDX-License-Identifier: GPL-3.0-or-later

import fs from "node:fs";
import path from "node:path";

const ROOT = process.cwd();
const VUE_DIR = path.join(ROOT, "src/vue");
const LUCIDE_ICONS_DIR = path.join(
  ROOT,
  "node_modules/lucide-vue-next/dist/esm/icons",
);
const OUT_DIR = path.join(ROOT, "src/native/assets/icons");

const CORE_ICONS = [
  "archive",
  "arrow-right-from-line",
  "check",
  "cloud",
  "copy-plus",
  "file-code",
  "folder-open",
  "info",
  "key",
  "keyboard",
  "layout-grid",
  "palette",
  "panel-right-open",
  "route",
  "search",
  "server",
  "shield",
  "square-split-horizontal",
  "square-split-vertical",
  "terminal",
  "type",
  "video",
  "x",
];

function pascalToKebab(name) {
  return name
    .replace(/([a-z0-9])([A-Z])/g, "$1-$2")
    .replace(/([A-Z])([A-Z][a-z])/g, "$1-$2")
    .replace(/([a-zA-Z])(\d+)/g, "$1-$2")
    .toLowerCase();
}

function collectFiles(dir) {
  const results = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      results.push(...collectFiles(full));
    } else if (entry.name.endsWith(".vue") || entry.name.endsWith(".ts")) {
      results.push(full);
    }
  }
  return results;
}

function collectUsedIcons() {
  const names = new Set(CORE_ICONS);
  const importRe = /import\s*\{([^}]+)\}\s*from\s*["']lucide-vue-next["']/g;

  for (const file of collectFiles(VUE_DIR)) {
    const content = fs.readFileSync(file, "utf8");
    let match;
    while ((match = importRe.exec(content)) !== null) {
      for (const raw of match[1].split(",")) {
        const cleaned = raw.trim().split(/\s+as\s+/)[0].trim();
        if (cleaned && /^[A-Z]/.test(cleaned)) {
          names.add(pascalToKebab(cleaned));
        }
      }
    }
  }
  return [...names].sort();
}

function renderAttrs(attrs) {
  return Object.entries(attrs)
    .filter(([k]) => k !== "key")
    .map(([k, v]) => `${k}="${String(v).replace(/"/g, "&quot;")}"`)
    .join(" ");
}

function convertJsToSvg(iconName) {
  const jsPath = path.join(LUCIDE_ICONS_DIR, `${iconName}.js`);
  if (!fs.existsSync(jsPath)) {
    return null;
  }
  const code = fs.readFileSync(jsPath, "utf8");
  const start = code.indexOf("createLucideIcon(");
  if (start === -1) return null;
  const arrStart = code.indexOf("[", start);
  const arrEnd = code.lastIndexOf("]);");
  if (arrStart === -1 || arrEnd === -1) return null;

  const nodes = Function(`"use strict"; return (${code.slice(arrStart, arrEnd + 1)});`)();
  const children = nodes
    .map(([tag, attrs]) => `<${tag} ${renderAttrs(attrs)}/>`)
    .join("");

  return `<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${children}</svg>\n`;
}

fs.mkdirSync(OUT_DIR, { recursive: true });
const icons = collectUsedIcons();
let written = 0;
const missing = [];

for (const name of icons) {
  const svg = convertJsToSvg(name);
  if (!svg) {
    missing.push(name);
    continue;
  }
  fs.writeFileSync(path.join(OUT_DIR, `${name}.svg`), svg, "utf8");
  written += 1;
}

console.log(`Synced ${written} official Lucide SVGs to src/native/assets/icons/`);
if (missing.length > 0) {
  console.warn(`Skipped ${missing.length} non-icon/aliased imports:`, missing.join(", "));
}
