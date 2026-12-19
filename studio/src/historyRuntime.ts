// Tauri-backed file IO for shared history steps (S28).
//
// `write_text_file` is implemented in the backend by
// `platform::write_file_atomically`: a same-directory temp file is written,
// fsync'd and renamed over the target; on any error the temp file is removed
// and the old target stays intact. `createFileEditCommand` additionally
// re-reads every target and refuses the write when the content changed since
// the step was prepared, so undo/redo never overwrites an external edit.

import { api } from "./api";
import type { FileTextIO } from "./history";

export const studioFileIO: FileTextIO = {
  readText(path: string): Promise<string> {
    return api.readTextFile(path);
  },
  writeText(path: string, content: string): Promise<void> {
    return api.writeTextFile(path, content);
  },
};
