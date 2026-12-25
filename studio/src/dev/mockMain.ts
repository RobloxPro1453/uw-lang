// Entry of `mock.html` (`npm run dev:mock`): installs the browser stand-in for the Tauri
// backend first, then starts Studio as usual. `index.html` never loads this file, so the
// production build does not contain it.
import { installTauriMock } from "./mockTauri";

installTauriMock();
await import("../main");
