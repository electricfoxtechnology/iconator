/**
 * Thin JS wrapper around the Iconator WASM module.
 *
 * SVG bytes are not in the WASM binary. `iconUrl` points at a host-supplied
 * asset base (local `../icons` by default, or an R2 public origin).
 */

import initWasm, {
  lookupFile as wasmLookupFile,
  lookupFolder as wasmLookupFolder,
} from "./pkg/iconator.js";

const DEFAULT_ICON_BASE = "../icons";

let iconBase = DEFAULT_ICON_BASE;
let ready = false;

function normaliseBase(base) {
  return String(base).replace(/\/+$/, "");
}

/**
 * @param {{ moduleUrl?: string, iconBase?: string }} [options]
 */
export async function init(options = {}) {
  const initArg = options.moduleUrl
    ? { module_or_path: options.moduleUrl }
    : undefined;
  await initWasm(initArg);
  if (options.iconBase != null) {
    iconBase = normaliseBase(options.iconBase);
  }
  ready = true;
}

export function setIconBase(base) {
  iconBase = normaliseBase(base);
}

export function getIconBase() {
  return iconBase;
}

/**
 * @param {string} path
 * @returns {number | undefined}
 */
export function lookupFile(path) {
  if (!ready) {
    throw new Error("iconator.init() must resolve before lookupFile");
  }
  const id = wasmLookupFile(path);
  return id === undefined ? undefined : id;
}

/**
 * @param {string} path
 * @returns {number | undefined}
 */
export function lookupFolder(path) {
  if (!ready) {
    throw new Error("iconator.init() must resolve before lookupFolder");
  }
  const id = wasmLookupFolder(path);
  return id === undefined ? undefined : id;
}

/**
 * @param {number} id
 * @param {string} [assetBase]
 * @returns {string}
 */
export function iconUrl(id, assetBase = iconBase) {
  return `${normaliseBase(assetBase)}/${id}.svg`;
}

export { DEFAULT_ICON_BASE };
