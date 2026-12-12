// Team panel: git status + diff for the workspace, and a shared team
// notebook stored at <workspace>/.uw-studio/notlar.md.

import { useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { Download, FileText, RefreshCw, Save, Upload, Users } from "lucide-react";
import { ask } from "@tauri-apps/plugin-dialog";
import { api, inTauri } from "../../api";
import { useStudio } from "../../store";

type ChangeKind =
  | "modified"
  | "untracked"
  | "renamed"
  | "copied"
  | "added"
  | "deleted"
  | "conflict"
  | "typechange"
  | "unknown";

interface GitChange {
  status: string; // raw XY, e.g. " M", "??", "R "
  kind: ChangeKind;
  label: string;
  color: string; // CSS var
  origPath: string; // rename source ("" when not a rename)
  path: string; // diff path: rename target, otherwise the path itself
}

const DIFF_LINE_CAP = 600;

// Unsaved team notes keyed by notes file path. Module-level (NOT a useRef)
// so a typed-but-unsaved note survives this panel unmounting and remounting
// in the same session (dockview close/reopen). store.tsx is out of scope for
// this lane, so the stash cannot outlive an app restart — after a restart
// the note starts from disk again (and a failed load still blocks saving).
const notesStash = new Map<string, string>();

/** Best-effort text of a readTextFile rejection. The Tauri backend returns
 *  Result<String, String> (studio/src-tauri/src/commands.rs read_text_file),
 *  so invoke() rejects with a plain string; handle Error-shaped values too. */
function readErrorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  if (e && typeof e === "object") {
    const o = e as { message?: unknown; code?: unknown };
    if (typeof o.message === "string") return o.message;
    if (typeof o.code === "number" || typeof o.code === "string") return String(o.code);
  }
  return String(e);
}

/** The backend surfaces IO failures as `"<path>: <std::io::Error>"`
 *  (commands.rs: `format!("{path}: {e}")`), so the OS message — including
 *  its locale-independent `(os error N)` suffix when present — is what the
 *  frontend sees. Strip the path prefix before phrase matching so a folder
 *  name that happens to contain e.g. "notfound" cannot false-positive. */
function errorDetailText(e: unknown, path?: string | null): string {
  let text = readErrorText(e);
  if (path) {
    const prefix = `${path}: `;
    if (text.startsWith(prefix)) text = text.slice(prefix.length);
  }
  return text;
}

/** True only for missing-file/missing-parent errors (os error 2/3:
 *  ERROR_FILE_NOT_FOUND / ERROR_PATH_NOT_FOUND) — the only read failures
 *  where starting from an empty note cannot overwrite unread content.
 *  Permission, lock and size-limit errors are NOT matched. */
function isMissingFileError(e: unknown, path?: string | null): boolean {
  if (e && typeof e === "object") {
    const o = e as { code?: unknown; kind?: unknown };
    if (o.code === 2 || o.code === 3 || o.code === "2" || o.code === "3") return true;
    if (typeof o.kind === "string" && o.kind.toLowerCase() === "notfound") return true;
  }
  const full = readErrorText(e).toLowerCase();
  if (/\(os error (2|3)\)/.test(full)) return true;
  const m = errorDetailText(e, path).toLowerCase();
  if (m.includes("no such file") || m.includes("file not found") || m.includes("path not found")) return true;
  if (m.includes("cannot find the file") || m.includes("cannot find the path")) return true;
  if (m.includes("error_file_not_found") || m.includes("error_path_not_found")) return true;
  // Localized Windows wording (e.g. Turkish) for the same OS errors; the
  // "(os error N)" check above is the locale-independent primary signal.
  if (m.includes("belirtilen") && m.includes("bul")) return true;
  if (m.includes("dosya bulunam") || m.includes("yol bulunam")) return true;
  return false;
}

const btnBase: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 5,
  height: 24,
  padding: "0 9px",
  borderRadius: 4,
  border: "1px solid var(--widget-border)",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12,
  whiteSpace: "nowrap",
  flexShrink: 0,
};

function btnHover(e: MouseEvent<HTMLButtonElement>, on: boolean, hoverBg: string, baseBg: string): void {
  e.currentTarget.style.background = on ? hoverBg : baseBg;
}

/** Browser download of a JSON payload via a Blob URL (export only — this
 *  never touches the notes file on disk). */
function downloadJsonFile(filename: string, payload: unknown): void {
  const blob = new Blob([`${JSON.stringify(payload, null, 2)}\n`], {
    type: "application/json;charset=utf-8",
  });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.style.display = "none";
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

interface TeamNotesImportPayload {
  notes: string;
  backup: boolean;
  incomplete: boolean;
  exportedAt: string | null;
}

/** Validate an imported team-notes JSON file (the shape `downloadJsonFile`
 *  exports through exportNotes): a JSON object whose `format` matches and
 *  whose `notes` is a string. Throws a user-facing Turkish message on any
 *  mismatch; callers must leave the current notes untouched in that case. */
function parseTeamNotesImport(text: string): TeamNotesImportPayload {
  let data: unknown;
  try {
    data = JSON.parse(text);
  } catch (e) {
    throw new Error(`geçerli JSON değil (${readErrorText(e)})`);
  }
  if (!data || typeof data !== "object" || Array.isArray(data)) {
    throw new Error("ekip notları çıktısı değil (JSON nesnesi bekleniyor)");
  }
  const o = data as Record<string, unknown>;
  if (o.format !== "uw-studio/team-notes") {
    throw new Error("ekip notları çıktısı değil (format alanı uyuşmuyor)");
  }
  if (typeof o.notes !== "string") {
    throw new Error("ekip notları çıktısı değil (notes alanı metin olmalı)");
  }
  return {
    notes: o.notes,
    backup: o.backup === true,
    incomplete: o.incomplete === true,
    exportedAt: typeof o.exportedAt === "string" ? o.exportedAt : null,
  };
}

const sectionLabel: CSSProperties = {
  fontSize: 11,
  fontWeight: 600,
  textTransform: "uppercase",
  letterSpacing: "0.06em",
  color: "var(--faint)",
  whiteSpace: "nowrap",
};

/** git quotes paths containing special / non-ASCII characters (core.quotePath):
 *  `"...\303\251..."` with C escapes and octal UTF-8 bytes. Undo that.
 *  No trimming: a quoted path may legitimately contain leading/trailing
 *  spaces that a trim would destroy. */
function unquoteGitPath(raw: string): string {
  const p = raw;
  if (p.length < 2 || p[0] !== '"' || p[p.length - 1] !== '"') return p;
  const inner = p.slice(1, -1);
  const bytes: number[] = [];
  const enc = new TextEncoder();
  const escapes: Record<string, number> = { n: 10, t: 9, r: 13, '"': 34, "\\": 92 };
  for (let i = 0; i < inner.length; ) {
    const ch = inner[i];
    if (ch === "\\" && i + 1 < inner.length) {
      const nxt = inner[i + 1];
      if (nxt >= "0" && nxt <= "7") {
        let j = i + 1;
        let oct = "";
        while (j < inner.length && oct.length < 3 && inner[j] >= "0" && inner[j] <= "7") {
          oct += inner[j];
          j++;
        }
        bytes.push(parseInt(oct, 8));
        i = j;
        continue;
      }
      const esc = escapes[nxt];
      if (esc !== undefined) bytes.push(esc);
      else for (const b of enc.encode(nxt)) bytes.push(b);
      i += 2;
      continue;
    }
    // Iterate by code point so astral characters (surrogate pairs) are
    // encoded whole instead of as replacement characters.
    const cp = inner.codePointAt(i) ?? ch.codePointAt(0) ?? 0;
    const whole = String.fromCodePoint(cp);
    for (const b of enc.encode(whole)) bytes.push(b);
    i += whole.length;
  }
  return new TextDecoder().decode(new Uint8Array(bytes));
}

/** Split a rename rest (`old -> new`) at the first ` -> ` that lies outside
 *  any quoted segment, so a filename like `"a -> b.txt" -> "c.txt"` (or a
 *  quoted unicode name) is not cut in the middle. */
function splitRename(rest: string): [string, string] | null {
  let inQuote = false;
  for (let i = 0; i < rest.length; i++) {
    const ch = rest[i];
    if (inQuote && ch === "\\") {
      i++;
      continue;
    }
    if (ch === '"') {
      inQuote = !inQuote;
      continue;
    }
    if (!inQuote && rest.startsWith(" -> ", i)) {
      return [rest.slice(0, i), rest.slice(i + 4)];
    }
  }
  return null;
}

/** Parse one `git status --porcelain` v1 line: XY + space + path, with
 *  renames as `R  old -> new`. */
function parsePorcelainLine(line: string): GitChange | null {
  if (line.length < 4) return null;
  const status = line.slice(0, 2);
  // Path starts right after "XY " — do not trim: filenames with leading or
  // trailing spaces are rare but real, and trimming would corrupt them.
  const rest = line.slice(3);
  if (rest === "") return null;

  let origPath = "";
  let path = unquoteGitPath(rest);
  if (status.includes("R") || status.includes("C")) {
    const split = splitRename(rest);
    if (split) {
      origPath = unquoteGitPath(split[0]);
      path = unquoteGitPath(split[1]);
    }
  }

  let kind: ChangeKind = "unknown";
  let label = status.trim() || "?";
  let color = "var(--muted)";
  if (status === "??") {
    kind = "untracked";
    label = "Yeni";
    color = "var(--success)";
  } else if (status.includes("R")) {
    kind = "renamed";
    label = "Taşındı";
    color = "var(--link)";
  } else if (status.includes("C")) {
    kind = "copied";
    label = "Kopya";
    color = "var(--link)";
  } else if (status.includes("U") || status === "AA" || status === "DD") {
    kind = "conflict";
    label = "Çakışma";
    color = "var(--error)";
  } else if (status.includes("D")) {
    kind = "deleted";
    label = "Silindi";
    color = "var(--error)";
  } else if (status.includes("A")) {
    kind = "added";
    label = "Eklendi";
    color = "var(--success)";
  } else if (status.includes("M")) {
    kind = "modified";
    label = "Değişti";
    color = "var(--warning)";
  } else if (status.includes("T")) {
    kind = "typechange";
    label = "Tür";
    color = "var(--warning)";
  }

  return { status, kind, label, color, origPath, path };
}

function diffLineStyle(line: string): CSSProperties {
  const base: CSSProperties = {
    display: "block",
    whiteSpace: "pre",
    padding: "0 8px",
  };
  if (line.startsWith("@@")) {
    return { ...base, color: "var(--link)", background: "rgba(77,170,252,0.10)" };
  }
  if (
    line.startsWith("diff --git") ||
    line.startsWith("index ") ||
    line.startsWith("---") ||
    line.startsWith("+++") ||
    line.startsWith("Binary files")
  ) {
    return { ...base, color: "var(--muted)" };
  }
  if (line.startsWith("+")) {
    return { ...base, color: "var(--success)", background: "rgba(63,185,80,0.12)" };
  }
  if (line.startsWith("-")) {
    return { ...base, color: "var(--error)", background: "rgba(248,81,73,0.12)" };
  }
  if (line.startsWith("\\")) {
    return { ...base, color: "var(--faint)", fontStyle: "italic" };
  }
  return { ...base, color: "var(--text)" };
}

export default function TeamPanel(_props: IDockviewPanelProps) {
  const { workspace, openEditor, pushConsole } = useStudio();

  const [changes, setChanges] = useState<GitChange[]>([]);
  const [statusError, setStatusError] = useState<string | null>(null);
  const [statusLoading, setStatusLoading] = useState(false);
  const [selected, setSelected] = useState<GitChange | null>(null);
  const [diffText, setDiffText] = useState("");
  const [diffError, setDiffError] = useState<string | null>(null);
  const [diffLoading, setDiffLoading] = useState(false);

  const [notes, setNotes] = useState("");
  const [savedNotes, setSavedNotes] = useState("");
  const [savingNotes, setSavingNotes] = useState(false);
  const [notesLoadError, setNotesLoadError] = useState<string | null>(null);
  const [notesLoaded, setNotesLoaded] = useState(false);
  const [exportWarning, setExportWarning] = useState<string | null>(null);
  const [importError, setImportError] = useState<string | null>(null);
  const [importWarning, setImportWarning] = useState<string | null>(null);
  const [diffNote, setDiffNote] = useState("");

  const diffToken = useRef(0);
  const statusToken = useRef(0);
  const notesToken = useRef(0);
  const savingRef = useRef(false);
  const notesPathRef = useRef<string | null>(null);
  const notesRef = useRef<{ path: string | null; notes: string; savedNotes: string }>({
    path: null,
    notes: "",
    savedNotes: "",
  });
  // Unsaved notes per workspace path live in the module-level notesStash
  // (above): a useRef here would die with the panel on unmount. Saving is
  // blocked until notesLoadedRef says the current file was really read
  // (or proven missing) — never overwrite content we failed to load.
  const notesLoadedRef = useRef(false);
  const notesImportRef = useRef<HTMLInputElement | null>(null);
  const prevWorkspaceRef = useRef<string | null>(null);

  const wsNorm = workspace ? workspace.replace(/\\/g, "/").replace(/\/+$/, "") : null;
  const notesPath = wsNorm ? `${wsNorm}/.uw-studio/notlar.md` : null;
  const notesDirty = notes !== savedNotes;

  const absoluteFor = useCallback(
    (rel: string) => (wsNorm ? `${wsNorm}/${rel.replace(/\\/g, "/")}` : rel),
    [wsNorm],
  );

  // Keep refs in sync for async guards / workspace-switch stash.
  useEffect(() => {
    notesPathRef.current = notesPath;
    notesRef.current = { path: notesPath, notes, savedNotes };
  }, [notesPath, notes, savedNotes]);

  const loadStatus = useCallback(async () => {
    if (!workspace) return;
    const token = ++statusToken.current;
    setStatusLoading(true);
    const stale = () => token !== statusToken.current;
    try {
      if (!inTauri) {
        if (stale()) return;
        setStatusError("Tarayıcı modunda git komutları çalışmaz — masaüstü uygulamasında açın.");
        setChanges([]);
        return;
      }
      const res = await api.runCaptureProg("git", ["status", "--porcelain"], workspace);
      if (stale()) return;
      if (res.code !== 0) {
        setStatusError(res.stderr.trim() || `git status çıkış kodu ${res.code}`);
        setChanges([]);
        return;
      }
      setStatusError(null);
      const parsed = res.stdout
        .split("\n")
        .map((l) => parsePorcelainLine(l.replace(/\r$/, "")))
        .filter((c): c is GitChange => c !== null);
      setChanges(parsed);
    } catch (e) {
      if (stale()) return;
      setStatusError(String(e));
      setChanges([]);
    } finally {
      if (!stale()) setStatusLoading(false);
    }
  }, [workspace]);

  const loadNotes = useCallback(async () => {
    if (!notesPath) return;
    if (!inTauri) {
      notesLoadedRef.current = false;
      setNotesLoaded(false);
      setNotesLoadError("notlar okunamadı: tarayıcı modunda dosyalar okunamaz");
      return;
    }
    const token = ++notesToken.current;
    const target = notesPath;
    // Block saving until this load succeeds (or proves the file missing):
    // a failed read must never let a later save overwrite unread content.
    notesLoadedRef.current = false;
    setNotesLoaded(false);
    setNotesLoadError(null);
    let baseline: string;
    try {
      baseline = await api.readTextFile(target);
    } catch (e) {
      if (token !== notesToken.current) return; // workspace moved on
      if (!isMissingFileError(e, target)) {
        setNotesLoadError(`notlar okunamadı: ${errorDetailText(e, target)}`);
        // Keep any stashed draft visible (save stays disabled); savedNotes
        // is left untouched so stash logic cannot discard the draft.
        const stashedFail = notesStash.get(target);
        setNotes(stashedFail !== undefined ? stashedFail : "");
        return;
      }
      // File (or its .uw-studio parent) really is missing: empty note,
      // first save creates it — this cannot overwrite existing content.
      baseline = "";
    }
    if (token !== notesToken.current) return; // workspace moved on
    notesLoadedRef.current = true;
    setNotesLoaded(true);
    setNotesLoadError(null);
    setExportWarning(null);
    setImportError(null);
    setImportWarning(null);
    setSavedNotes(baseline);
    const stashed = notesStash.get(target);
    setNotes(stashed !== undefined ? stashed : baseline);
  }, [notesPath]);

  // Stash dirty notes when the panel unmounts. The module-level map
  // survives unmount (a useRef would die with this component); restore
  // happens in loadNotes on the next mount. Skipped while the current
  // file was never successfully loaded, so a still-pending/failed load
  // cannot delete a previously stashed draft.
  useEffect(
    () => () => {
      const cur = notesRef.current;
      if (cur.path && notesLoadedRef.current) {
        if (cur.notes !== cur.savedNotes) notesStash.set(cur.path, cur.notes);
        else notesStash.delete(cur.path);
      }
    },
    [],
  );

  // (Re)load when the workspace changes; drop stale diff/notes state.
  useEffect(() => {
    // Stash unsaved notes under the workspace we are leaving (derived from
    // the previous workspace value — notesRef.path may already point at the
    // new one after this render) and drop a stale stash once clean.
    const prevWs = prevWorkspaceRef.current;
    prevWorkspaceRef.current = workspace;
    if (prevWs && prevWs !== workspace) {
      const prevPath = `${prevWs.replace(/\\/g, "/").replace(/\/+$/, "")}/.uw-studio/notlar.md`;
      const cur = notesRef.current;
      // notesLoadedRef still describes the workspace being left here; skip
      // stash replacement when its notes were never (successfully) read.
      if (notesLoadedRef.current) {
        if (cur.notes !== cur.savedNotes) notesStash.set(prevPath, cur.notes);
        else notesStash.delete(prevPath);
      }
    }
    setSelected(null);
    setDiffText("");
    setDiffError(null);
    setDiffLoading(false);
    setDiffNote("");
    setNotes("");
    setSavedNotes("");
    setNotesLoadError(null);
    setExportWarning(null);
    setImportError(null);
    setImportWarning(null);
    notesLoadedRef.current = false;
    setNotesLoaded(false);
    setChanges([]);
    setStatusError(null);
    if (!workspace) return;
    void loadStatus();
    void loadNotes();
  }, [workspace, loadStatus, loadNotes]);

  const selectChange = useCallback(
    async (change: GitChange) => {
      if (!workspace) return;
      const token = ++diffToken.current;
      setSelected(change);
      setDiffText("");
      setDiffError(null);
      setDiffNote("");
      if (!inTauri) {
        setDiffLoading(false);
        setDiffError("Tarayıcı modunda git komutları çalışmaz — masaüstü uygulamasında açın.");
        return;
      }
      setDiffLoading(true);
      try {
        // `git diff` alone shows only unstaged changes, so a staged-only
        // change (the common case after `git add`) looks misleadingly
        // empty. Fetch both and combine them.
        const [unstaged, cached] = await Promise.all([
          api.runCaptureProg("git", ["diff", "--", change.path], workspace),
          api.runCaptureProg("git", ["diff", "--cached", "--", change.path], workspace),
        ]);
        if (token !== diffToken.current) return; // superseded by a newer click
        if (unstaged.code !== 0 && cached.code !== 0) {
          setDiffError(unstaged.stderr.trim() || cached.stderr.trim() || `git diff çıkış kodu ${unstaged.code}`);
          return;
        }
        const u = unstaged.stdout.trim() !== "" ? unstaged.stdout : "";
        const c = cached.stdout.trim() !== "" ? cached.stdout : "";
        if (u !== "" && c !== "") {
          setDiffText(`${u.replace(/\n?$/, "\n")}\n──── sahnelenmiş (staged) fark ────\n${c}`);
          setDiffNote("Sahnelenmemiş ve sahnelenmiş farklar birlikte gösteriliyor.");
        } else if (c !== "") {
          setDiffText(c);
          setDiffNote("Sahnelenmiş (staged) fark gösteriliyor — çalışma ağacında ayrıca fark yok.");
        } else {
          setDiffText(u);
          setDiffNote("");
        }
      } catch (e) {
        if (token !== diffToken.current) return;
        setDiffError(String(e));
      } finally {
        if (token === diffToken.current) setDiffLoading(false);
      }
    },
    [workspace],
  );

  const saveNotes = useCallback(async () => {
    if (!notesPath || savingRef.current) return;
    if (!notesLoadedRef.current) {
      // The current notes file was never successfully read (or proven
      // missing this session): refuse so unread content is not overwritten.
      pushConsole("Notlar okunmadan kaydedilemez — önce yeniden deneyin.");
      return;
    }
    savingRef.current = true;
    setSavingNotes(true);
    const target = notesPath;
    const snapshot = notes;
    const token = notesToken.current;
    try {
      await api.writeTextFile(target, snapshot);
      notesStash.delete(target);
      if (notesPathRef.current === target && notesToken.current === token) {
        // Only the snapshot becomes "saved": edits typed while the write
        // was in flight stay dirty instead of being falsely marked saved.
        setSavedNotes(snapshot);
        pushConsole("Ekip notları kaydedildi");
      } else {
        // Workspace changed mid-save: the write still landed on the old
        // file, but do not touch the new workspace's notes state.
        pushConsole("Ekip notları kaydedildi");
      }
    } catch (e) {
      pushConsole(`Ekip notları kaydedilemedi: ${String(e)}`);
    } finally {
      savingRef.current = false;
      setSavingNotes(false);
    }
  }, [notesPath, notes, pushConsole]);

  // Export is read-only: it never calls saveNotes/writeTextFile. The guard
  // decision mirrors saveNotes (notesLoadedRef is the authority, `notes`
  // is the same snapshot save would write): only a successfully read (or
  // proven-missing) file exports as the real notes. When the read failed,
  // a non-empty restored draft may still be rescued, but only as a clearly
  // labelled backup (filename, payload flags/warning and console line),
  // because the disk content is unknown and may be missing from it; an
  // empty draft or a still-pending/unknown load exports nothing and shows
  // the guard warning instead.
  const exportNotes = () => {
    if (!notesPath) return;
    setExportWarning(null);
    const snapshot = notes;
    if (!notesLoadedRef.current) {
      if (notesLoadError && snapshot !== "") {
        downloadJsonFile("ekip-notlari-yedek-kopya.json", {
          format: "uw-studio/team-notes",
          version: 1,
          exportedAt: new Date().toISOString(),
          source: ".uw-studio/notlar.md",
          backup: true,
          incomplete: true,
          guardBlocked: true,
          uyari:
            "YEDEK KOPYA: Diskteki notlar okunamadı; bu dosya yalnız o anki kaydedilmemiş taslağı içerir ve eksik olabilir — tam notların yerine geçmez.",
          notes: snapshot,
        });
        pushConsole(
          "Ekip notları yedek kopyası indirildi — diskteki notlar okunamadı, bu dosya eksik olabilir.",
        );
        return;
      }
      const warning = "Notlar okunmadan indirilemez — önce yeniden deneyin.";
      setExportWarning(warning);
      pushConsole(warning);
      return;
    }
    const unsavedChanges = snapshot !== savedNotes;
    downloadJsonFile("ekip-notlari.json", {
      format: "uw-studio/team-notes",
      version: 1,
      exportedAt: new Date().toISOString(),
      source: ".uw-studio/notlar.md",
      backup: false,
      incomplete: false,
      unsavedChanges,
      notes: snapshot,
    });
    pushConsole(
      unsavedChanges
        ? "Ekip notları indiriliyor (kaydedilmemiş değişiklikler dâhil; dosyaya kaydedilmedi)"
        : "Ekip notları indiriliyor",
    );
  };

  // Import is the export's counterpart and obeys the exact same guard:
  // it NEVER writes the notes file (no writeTextFile, no saveNotes call) —
  // a successful import only calls setNotes, the same state path as typing,
  // so the dirty dot, the stash-on-unmount/switch logic and the saveNotes
  // refusal all apply unchanged. `savedNotes` is never touched here, so an
  // import that differs from disk stays dirty until the user saves it.
  //
  // Guard-blocked case (mirrors export's backup semantics): while
  // notesLoadedRef is false the disk content is unknown (notesLoadError set
  // or load still pending), so the file may only be shown as a rescue
  // display — notesLoadError/notesLoaded/notesLoadedRef/savedNotes and the
  // stash are all left alone, the textarea stays disabled, saving stays
  // refused, and nothing claims the imported text is the saved state.
  // The user can still rescue it onwards via the backup export.
  // Onaylar dialog eklentisinin ask() işleviyle sorulur (window.confirm bu
  // kabukta görünmeden false dönebiliyor). Sorulamayan onay "hayır" sayılır
  // ve konsola yazılır — sessiz kilitlenme yok.
  const askConfirm = async (message: string): Promise<boolean> => {
    try {
      return await ask(message, { title: "UW Studio", kind: "warning" });
    } catch (e) {
      pushConsole(`Onay sorulamadı: ${String(e)}`);
      return false;
    }
  };

  const importNotesFile = async (file: File) => {
    if (!notesPath) return;
    const target = notesPath;
    const token = notesToken.current;
    setImportError(null);
    let payload: TeamNotesImportPayload;
    try {
      const text = await file.text();
      if (notesPathRef.current !== target || notesToken.current !== token) return;
      payload = parseTeamNotesImport(text);
    } catch (e) {
      if (notesPathRef.current !== target || notesToken.current !== token) return;
      const msg = `Notlar yüklenemedi: ${readErrorText(e)}`;
      setImportError(msg);
      pushConsole(msg);
      return;
    }
    // Re-read live state after the async read: a load may have settled (or
    // failed) while the file was being read, and notesRef is kept in sync
    // by the effect above, unlike this closure's notes/savedNotes snapshot.
    const cur = notesRef.current;
    if (cur.path !== target) return;
    const blocked = !notesLoadedRef.current;
    const rescueCopy = payload.backup || payload.incomplete;
    if (
      rescueCopy &&
      !(await askConfirm(
        "Bu dosya eksik bir yedek kopya: diskteki ekip notlarının tamamı olmayabilir.\n" +
          "Yine de bu içeriği editöre yüklemek istiyor musun?",
      ))
    ) {
      pushConsole("Notlar yüklenmedi (kullanıcı iptal etti)");
      return;
    }
    if (
      blocked &&
      !(await askConfirm(
        "Diskteki ekip notları okunamadı; bu dosya yalnız kurtarma gösterimi olarak yüklenir.\n" +
          "İçerik kaydedilmiş sayılmaz ve kaydetme, notlar başarıyla yeniden okunana kadar kapalı kalır.\n" +
          "Yine de yüklemek istiyor musun?",
      ))
    ) {
      pushConsole("Notlar yüklenmedi (kullanıcı iptal etti)");
      return;
    }
    const overwritesDraft = cur.notes !== cur.savedNotes && cur.notes !== payload.notes;
    if (
      overwritesDraft &&
      !(await askConfirm(
        "Kaydedilmemiş ekip notlarınız var.\n" +
          "Yüklenen dosya bu değişikliklerin üzerine yazacak. Yine de yüklemek istiyor musun?",
      ))
    ) {
      pushConsole("Notlar yüklenmedi (kullanıcı iptal etti)");
      return;
    }
    if (notesPathRef.current !== target || notesToken.current !== token) return;
    // A still-pending load must not land after this apply and silently
    // overwrite the rescue display (its token check makes it return).
    if (blocked) notesToken.current += 1;
    setNotes(payload.notes);
    setImportError(null);
    const provenance = `"${file.name}"${payload.exportedAt ? ` (dışarı aktarma: ${payload.exportedAt})` : ""}`;
    if (blocked) {
      setImportWarning(
        "Kurtarma gösterimi: bu içerik dosyadan yüklendi ama diskteki notlar okunamadığı için kaydedilmedi — kaydetmek için notları yeniden okuyun.",
      );
      pushConsole(
        `Ekip notları dosyadan yüklendi — kurtarma gösterimi (${provenance}): diskteki notlar okunamadı, içerik kaydedilmedi.${
          rescueCopy ? " Dosya eksik bir yedek kopyadır." : ""
        }`,
      );
    } else {
      setImportWarning(
        rescueCopy
          ? "Eksik yedek kopya yüklendi: bu içerik diskteki notların tamamı olmayabilir — kaydetmeden önce gözden geçirin."
          : null,
      );
      pushConsole(
        `Ekip notları dosyadan yüklendi (${provenance}) — henüz kaydedilmedi; kaydetmek için "Notları kaydet"e basın.${
          rescueCopy ? " UYARI: dosya eksik bir yedek kopyadır." : ""
        }`,
      );
    }
  };

  if (!workspace || !wsNorm) {
    return (
      <div
        style={{
          display: "flex",
          flexDirection: "column",
          alignItems: "center",
          justifyContent: "center",
          gap: 8,
          height: "100%",
          padding: 16,
          textAlign: "center",
          background: "var(--bg)",
        }}
      >
        <Users size={20} color="var(--muted)" />
        <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 360 }}>
          Önce bir klasör açın — Ekip paneli çalışma alanının git durumunu ve notlarını gösterir.
        </span>
      </div>
    );
  }

  const diffLines = diffText.replace(/\r\n/g, "\n").split("\n");
  if (diffLines.length > 0 && diffLines[diffLines.length - 1] === "") diffLines.pop();
  const shownDiffLines = diffLines.slice(0, DIFF_LINE_CAP);

  const openSelected = selected ? () => openEditor(absoluteFor(selected.path)) : null;

  return (
    <div
      style={{
        display: "flex",
        flexDirection: "column",
        height: "100%",
        minHeight: 0,
        background: "var(--bg)",
      }}
    >
      {/* Top row: changes (320px) + diff */}
      <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
        {/* Changes */}
        <div
          style={{
            width: 320,
            flexShrink: 0,
            display: "flex",
            flexDirection: "column",
            minHeight: 0,
            borderRight: "1px solid var(--border)",
          }}
        >
          <div
            style={{
              height: 28,
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              gap: 8,
              padding: "0 8px",
              background: "var(--chrome)",
              borderBottom: "1px solid var(--border)",
            }}
          >
            <span style={sectionLabel}>Değişiklikler</span>
            {changes.length > 0 ? (
              <span
                style={{
                  fontFamily: "'Cascadia Code', Consolas, monospace",
                  fontSize: 11,
                  color: "var(--muted)",
                }}
              >
                {changes.length}
              </span>
            ) : null}
            <span style={{ flex: 1 }} />
            <button
              type="button"
              aria-label="Yenile"
              title="Git durumunu yenile"
              disabled={statusLoading}
              style={{ ...btnBase, width: 24, height: 24, padding: 0, justifyContent: "center", border: "none", background: "transparent", opacity: statusLoading ? 0.5 : 1 }}
              onMouseEnter={(e) => {
                if (!statusLoading) e.currentTarget.style.background = "var(--surface-hover)";
              }}
              onMouseLeave={(e) => {
                e.currentTarget.style.background = "transparent";
              }}
              onClick={() => void loadStatus()}
            >
              <RefreshCw size={14} />
            </button>
          </div>

          {statusError ? (
            <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: 10 }}>
              <pre
                className="mono"
                style={{
                  margin: 0,
                  whiteSpace: "pre-wrap",
                  wordBreak: "break-word",
                  fontSize: 12,
                  color: "var(--error)",
                  userSelect: "text",
                }}
              >
                {statusError}
              </pre>
              <div style={{ color: "var(--muted)", fontSize: 12, marginTop: 6 }}>
                git kurulu değilse bu bölüm çalışmaz.
              </div>
            </div>
          ) : statusLoading && changes.length === 0 ? (
            <div style={{ padding: 10, color: "var(--muted)", fontSize: 12 }}>
              Git durumu yükleniyor…
            </div>
          ) : changes.length === 0 ? (
            <div
              style={{
                flex: 1,
                display: "flex",
                flexDirection: "column",
                alignItems: "center",
                justifyContent: "center",
                gap: 8,
                padding: 16,
                textAlign: "center",
              }}
            >
              <FileText size={20} color="var(--muted)" />
              <span style={{ color: "var(--muted)", fontSize: 12, maxWidth: 260 }}>
                Değişiklik yok — çalışma ağacı temiz.
              </span>
            </div>
          ) : (
            <div style={{ flex: 1, minHeight: 0, overflowY: "auto" }}>
              {changes.map((c, i) => {
                const isSelected =
                  selected !== null &&
                  selected.status === c.status &&
                  selected.path === c.path &&
                  selected.origPath === c.origPath;
                const displayPath = c.origPath ? `${c.origPath} → ${c.path}` : c.path;
                return (
                  <div
                    key={`${c.status}:${c.origPath}:${c.path}:${i}`}
                    role="button"
                    tabIndex={0}
                    title={`${c.status}  ${displayPath}`}
                    aria-selected={isSelected}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      gap: 8,
                      padding: "5px 8px",
                      cursor: "pointer",
                      background: isSelected ? "var(--list-selected)" : "transparent",
                    }}
                    onMouseEnter={(e) => {
                      if (!isSelected) e.currentTarget.style.background = "var(--surface-hover)";
                    }}
                    onMouseLeave={(e) => {
                      e.currentTarget.style.background = isSelected
                        ? "var(--list-selected)"
                        : "transparent";
                    }}
                    onClick={() => void selectChange(c)}
                    onKeyDown={(e: KeyboardEvent<HTMLDivElement>) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        void selectChange(c);
                      }
                    }}
                  >
                    <span
                      style={{
                        display: "inline-flex",
                        alignItems: "center",
                        justifyContent: "center",
                        height: 18,
                        padding: "0 6px",
                        borderRadius: 2,
                        border: `1px solid ${c.color}`,
                        color: c.color,
                        fontSize: 11,
                        fontWeight: 600,
                        whiteSpace: "nowrap",
                        flexShrink: 0,
                      }}
                    >
                      {c.label}
                    </span>
                    <span
                      className="mono"
                      style={{
                        fontSize: 12,
                        color: "var(--text)",
                        whiteSpace: "nowrap",
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        minWidth: 0,
                      }}
                    >
                      {displayPath}
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Diff */}
        <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column", minHeight: 0 }}>
          <div
            style={{
              height: 28,
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              gap: 8,
              padding: "0 8px",
              background: "var(--chrome)",
              borderBottom: "1px solid var(--border)",
              minWidth: 0,
            }}
          >
            <FileText size={13} color="var(--muted)" style={{ flexShrink: 0 }} />
            {selected ? (
              <span
                className="mono"
                title={selected.path}
                style={{
                  fontSize: 12,
                  color: "var(--text)",
                  whiteSpace: "nowrap",
                  overflow: "hidden",
                  textOverflow: "ellipsis",
                  minWidth: 0,
                }}
              >
                {selected.path}
              </span>
            ) : (
              <span style={sectionLabel}>Fark</span>
            )}
          </div>

          <div style={{ flex: 1, minHeight: 0, overflowY: "auto" }}>
            {!selected ? (
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "center",
                  padding: 16,
                }}
              >
                <span style={{ color: "var(--muted)", fontSize: 12 }}>
                  Farkı görmek için soldan bir değişikliğe tıklayın.
                </span>
              </div>
            ) : diffLoading ? (
              <div style={{ padding: 10, color: "var(--muted)", fontSize: 12 }}>Fark yükleniyor…</div>
            ) : diffError ? (
              <div style={{ padding: 10 }}>
                <pre
                  className="mono"
                  style={{
                    margin: 0,
                    whiteSpace: "pre-wrap",
                    wordBreak: "break-word",
                    fontSize: 12,
                    color: "var(--error)",
                    userSelect: "text",
                  }}
                >
                  {diffError}
                </pre>
                <div style={{ color: "var(--muted)", fontSize: 12, marginTop: 6 }}>
                  git kurulu değilse bu bölüm çalışmaz.
                </div>
              </div>
            ) : diffLines.length === 0 ? (
              <div
                style={{
                  display: "flex",
                  flexDirection: "column",
                  alignItems: "flex-start",
                  gap: 8,
                  padding: 10,
                }}
              >
                <span style={{ color: "var(--muted)", fontSize: 12 }}>
                  {selected.kind === "untracked"
                    ? "Yeni dosya (diff yok) — içerik için editörde açın."
                    : "Bu dosyada sahnelenmiş ya da sahnelenmemiş fark yok — dosya silinmiş olabilir."}
                </span>
                {openSelected && selected.kind !== "deleted" ? (
                  <button
                    type="button"
                    title="Dosyayı editörde aç"
                    style={btnBase}
                    onMouseEnter={(e) => btnHover(e, true, "var(--btn-secondary-hover)", "var(--btn-secondary)")}
                    onMouseLeave={(e) => btnHover(e, false, "var(--btn-secondary-hover)", "var(--btn-secondary)")}
                    onClick={openSelected}
                  >
                    <FileText size={13} />
                    Editörde aç
                  </button>
                ) : null}
              </div>
            ) : (
              <>
                {diffNote ? (
                  <div
                    style={{
                      padding: "6px 8px",
                      color: "var(--link)",
                      fontSize: 12,
                      borderBottom: "1px solid var(--border)",
                    }}
                  >
                    {diffNote}
                  </div>
                ) : null}
                {diffLines.length > DIFF_LINE_CAP ? (
                  <div
                    style={{
                      padding: "6px 8px",
                      color: "var(--muted)",
                      fontSize: 12,
                      borderBottom: "1px solid var(--border)",
                    }}
                  >
                    İlk {DIFF_LINE_CAP} satır gösteriliyor (toplam {diffLines.length} satır).
                  </div>
                ) : null}
                <pre
                  className="mono"
                  style={{
                    margin: 0,
                    padding: "6px 0",
                    fontSize: 12,
                    lineHeight: 1.5,
                    userSelect: "text",
                  }}
                >
                  {shownDiffLines.map((line, i) => (
                    <span key={i} style={diffLineStyle(line)}>
                      {line === "" ? " " : line}
                    </span>
                  ))}
                </pre>
              </>
            )}
          </div>
        </div>
      </div>

      {/* Team notes */}
      <div
        style={{
          height: 180,
          flexShrink: 0,
          display: "flex",
          flexDirection: "column",
          borderTop: "1px solid var(--border)",
          background: "var(--chrome)",
        }}
      >
        <div
          style={{
            height: 28,
            flexShrink: 0,
            display: "flex",
            alignItems: "center",
            gap: 8,
            padding: "0 8px",
          }}
        >
          <span style={sectionLabel}>Ekip notları</span>
          {notesDirty ? (
            <span
              title="Kaydedilmemiş değişiklik var"
              style={{
                width: 7,
                height: 7,
                borderRadius: "50%",
                background: "var(--warning)",
                flexShrink: 0,
              }}
            />
          ) : null}
          <span
            className="mono"
            title={notesPath ?? undefined}
            style={{
              fontSize: 11,
              color: "var(--faint)",
              whiteSpace: "nowrap",
              overflow: "hidden",
              textOverflow: "ellipsis",
              minWidth: 0,
            }}
          >
            .uw-studio/notlar.md
          </span>
          <span style={{ flex: 1 }} />
          <input
            ref={notesImportRef}
            type="file"
            accept="application/json,.json"
            style={{ display: "none" }}
            onChange={(e) => {
              const f = e.target.files?.[0];
              // Reset so re-picking the same file (after an error or a
              // cancelled confirm) fires onChange again.
              e.target.value = "";
              if (f) void importNotesFile(f);
            }}
          />
          <button
            type="button"
            aria-label="Notları yükle"
            title={
              notesLoaded
                ? "Notları JSON dosyasından yükle (henüz kaydetmez)"
                : "Disk okunamadı — dosyayı yalnız kurtarma gösterimi olarak yükler (kaydetmez)"
            }
            style={{ ...btnBase, width: 24, height: 24, padding: 0, justifyContent: "center", border: "none", background: "transparent" }}
            onMouseEnter={(e) => {
              e.currentTarget.style.background = "var(--surface-hover)";
            }}
            onMouseLeave={(e) => {
              e.currentTarget.style.background = "transparent";
            }}
            onClick={() => notesImportRef.current?.click()}
          >
            <Upload size={14} />
          </button>
          <button
            type="button"
            aria-label="Notları indir"
            title={
              notesLoaded
                ? "Notları JSON olarak indir (kaydetmez)"
                : notesLoadError && notes !== ""
                  ? "Disk okunamadı — yalnız taslağın yedek kopyasını indirir"
                  : "Önce notların okunması gerek"
            }
            style={{ ...btnBase, width: 24, height: 24, padding: 0, justifyContent: "center", border: "none", background: "transparent" }}
            onMouseEnter={(e) => {
              e.currentTarget.style.background = "var(--surface-hover)";
            }}
            onMouseLeave={(e) => {
              e.currentTarget.style.background = "transparent";
            }}
            onClick={exportNotes}
          >
            <Download size={14} />
          </button>
          <button
            type="button"
            aria-label="Notları kaydet"
            title={notesLoaded ? "Notları kaydet" : "Önce notların okunması gerek"}
            disabled={savingNotes || !notesLoaded}
            style={{
              ...btnBase,
              width: 24,
              height: 24,
              padding: 0,
              justifyContent: "center",
              border: "none",
              background: "var(--accent)",
              color: "#fff",
              opacity: savingNotes || !notesLoaded ? 0.5 : 1,
            }}
            onMouseEnter={(e) => {
              if (!savingNotes && notesLoaded) e.currentTarget.style.background = "var(--accent-hover)";
            }}
            onMouseLeave={(e) => {
              e.currentTarget.style.background = "var(--accent)";
            }}
            onClick={() => void saveNotes()}
          >
            <Save size={14} />
          </button>
        </div>
        {notesLoadError ? (
          <div
            role="alert"
            style={{
              flexShrink: 0,
              display: "flex",
              alignItems: "center",
              gap: 8,
              padding: "6px 8px",
              fontSize: 12,
              color: "var(--error)",
              borderTop: "1px solid var(--border)",
            }}
          >
            <span style={{ minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
              {notesLoadError}
            </span>
            <span style={{ flex: 1 }} />
            <button
              type="button"
              title="Notları yeniden okumayı dene"
              style={btnBase}
              onMouseEnter={(e) => btnHover(e, true, "var(--btn-secondary-hover)", "var(--btn-secondary)")}
              onMouseLeave={(e) => btnHover(e, false, "var(--btn-secondary-hover)", "var(--btn-secondary)")}
              onClick={() => void loadNotes()}
            >
              <RefreshCw size={13} />
              Tekrar dene
            </button>
          </div>
        ) : null}
        {exportWarning ? (
          <div
            role="alert"
            style={{
              flexShrink: 0,
              padding: "6px 8px",
              fontSize: 12,
              color: "var(--warning)",
              borderTop: "1px solid var(--border)",
            }}
          >
            {exportWarning}
          </div>
        ) : null}
        {importError ? (
          <div
            role="alert"
            style={{
              flexShrink: 0,
              padding: "6px 8px",
              fontSize: 12,
              color: "var(--error)",
              borderTop: "1px solid var(--border)",
            }}
          >
            {importError}
          </div>
        ) : null}
        {importWarning ? (
          <div
            role="alert"
            style={{
              flexShrink: 0,
              padding: "6px 8px",
              fontSize: 12,
              color: "var(--warning)",
              borderTop: "1px solid var(--border)",
            }}
          >
            {importWarning}
          </div>
        ) : null}
        <textarea
          value={notes}
          disabled={!notesLoaded}
          placeholder="Ekip notları için buraya yazın (dosya yoksa ilk kaydetmede oluşur)."
          style={{
            flex: 1,
            minHeight: 0,
            margin: "0 8px 8px",
            padding: "8px 10px",
            resize: "none",
            background: "var(--input-bg)",
            border: "1px solid var(--input-border)",
            borderRadius: 2,
            color: "var(--text)",
            fontFamily: "'Cascadia Code', Consolas, monospace",
            fontSize: 12.5,
            lineHeight: 1.5,
            outline: "none",
            userSelect: "text",
          }}
          onChange={(e) => setNotes(e.target.value)}
          onFocus={(e) => {
            e.currentTarget.style.borderColor = "var(--accent)";
          }}
          onBlur={(e) => {
            e.currentTarget.style.borderColor = "var(--input-border)";
          }}
        />
      </div>
    </div>
  );
}
