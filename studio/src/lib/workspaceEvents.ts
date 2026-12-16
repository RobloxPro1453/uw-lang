// Cross-panel workspace file events: keeps the Explorer tree and Monaco
// IntelliSense symbol cache immediately in sync whenever any panel (Map,
// Atlas, Tables, Editor, Forge…) creates or modifies `.uw` files on disk.

export const EXPLORER_REFRESH_EVENT = "uw-explorer-refresh";

export interface ExplorerRefreshDetail {
  /** Optional relative folder to auto-expand (e.g. "features" or "lib"). */
  expandDir?: string;
  /** Also invalidate cached Monaco workspace symbols (defaults to true). */
  refreshSymbols?: boolean;
}

export function notifyExplorerRefresh(detail: ExplorerRefreshDetail = {}): void {
  if (typeof window === "undefined") return;
  window.dispatchEvent(
    new CustomEvent<ExplorerRefreshDetail>(EXPLORER_REFRESH_EVENT, {
      detail: { refreshSymbols: true, ...detail },
    }),
  );
}
