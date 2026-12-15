#!/usr/bin/env node
/**
 * Same-origin static server for the WASM demo.
 * Serves the repo root so /web/index.html, /web/pkg/*.wasm, and /icons/*.svg
 * resolve. Node stdlib only — no extra packages.
 */
import http from "node:http";
import fs from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(process.env.ROOT ?? path.join(__dirname, ".."));
const port = Number(process.env.PORT ?? 8765);

const TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".svg": "image/svg+xml",
  ".wasm": "application/wasm",
  ".map": "application/json",
  ".ts": "text/plain; charset=utf-8",
};

function safeJoin(urlPath) {
  const decoded = decodeURIComponent(urlPath.split("?")[0]);
  const rel = decoded.replace(/^\/+/, "");
  const abs = path.resolve(root, rel);
  const relToRoot = path.relative(root, abs);
  if (relToRoot.startsWith("..") || path.isAbsolute(relToRoot)) {
    return null;
  }
  return abs;
}

const server = http.createServer(async (req, res) => {
  const abs = safeJoin(req.url ?? "/");
  if (!abs) {
    res.writeHead(400).end("bad path");
    return;
  }

  let file = abs;
  try {
    const stat = await fs.stat(file);
    if (stat.isDirectory()) {
      file = path.join(file, "index.html");
    }
  } catch {
    res.writeHead(404).end("not found");
    return;
  }

  try {
    const body = await fs.readFile(file);
    const type = TYPES[path.extname(file)] ?? "application/octet-stream";
    res.writeHead(200, { "content-type": type, "cache-control": "no-store" });
    res.end(body);
  } catch {
    res.writeHead(404).end("not found");
  }
});

server.listen(port, "127.0.0.1", () => {
  process.stdout.write(`iconator static server http://127.0.0.1:${port}/web/\n`);
});
