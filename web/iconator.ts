/**
 * TypeScript surface for the Iconator WASM wrapper.
 * The demo loads `iconator.js` directly; this file documents the public API.
 */

export interface InitOptions {
  /** Override the wasm-pack module URL. */
  moduleUrl?: string;
  /**
   * Origin (or relative path) that hosts `{id}.svg`.
   * Default: `../icons`. Production: an R2 custom domain, e.g.
   * `https://icons.example.com`.
   */
  iconBase?: string;
}

export declare function init(options?: InitOptions): Promise<void>;
export declare function setIconBase(base: string): void;
export declare function getIconBase(): string;
export declare function lookupFile(path: string): number | undefined;
export declare function lookupFolder(path: string): number | undefined;
export declare function iconUrl(id: number, assetBase?: string): string;
export declare const DEFAULT_ICON_BASE: string;
