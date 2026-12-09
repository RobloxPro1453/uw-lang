// Team panel: git status + diff for the workspace, and a shared team
// notebook stored at <workspace>/.uw-studio/notlar.md.

import { useCallback, useEffect, useRef, useState } from "react";
import type { CSSProperties, KeyboardEvent, MouseEvent } from "react";
import type { IDockviewPanelProps } from "dockview-react";
import { FileText, RefreshCw, Save, Users } from "lucide-react";
import { api, inTauri } from "../api";
import { useStudio } from "../store";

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

const btnBase: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 5,
  height: 22,
  padding: "0 8px",
  borderRadius: 2,
  border: "1px solid transparent",
  background: "var(--btn-secondary)",
  color: "var(--text)",
  fontSize: 12,
  whiteSpace: "nowrap",
  flexShrink: 0,
};

function btnHover(e: MouseEvent<HTMLButtonElement>, on: boolean, hoverBg: string, baseBg: string): void {
  e.currentTarget.style.background = on ? hoverBg : baseBg;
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
 *  `"...\303\251..."` with C escapes and octal UTF-8 bytes. Undo that. */
function unquoteGitPath(raw: string): string {
  const p = raw.trim();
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
      bytes.push(escapes[nxt] ?? enc.encode(nxt)[0] ?? 92);
      i += 2;
      continue;
    }
    for (const b of enc.encode(ch)) bytes.push(b);
    i++;
  }
  return new TextDecoder().decode(new Uint8Array(bytes));
}

/** Parse one `git status --porcelain` v1 line: XY + space + path, with
 *  renames as `R  old -> new`. */
function parsePorcelainLine(line: string): GitChange | null {
  if (line.length < 4) return null;
  const status = line.slice(0, 2);
  const rest = line.slice(3).trim();
  if (!rest) return null;

  let origPath = "";
  let path = unquoteGitPath(rest);
  if ((status.includes("R") || status.includes("C")) && rest.includes(" -> ")) {
    const idx = rest.indexOf(" -> ");
    origPath = unquoteGitPath(rest.slice(0, idx));
    path = unquoteGitPath(rest.slice(idx + 4));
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

  const diffToken = useRef(0);

  const wsNorm = workspace ? workspace.replace(/\\/g, "/").replace(/\/+$/, "") : null;
  const notesPath = wsNorm ? `${wsNorm}/.uw-studio/notlar.md` : null;
  const notesDirty = notes !== savedNotes;

  const absoluteFor = useCallback(
    (rel: string) => (wsNorm ? `${wsNorm}/${rel.replace(/\\/g, "/")}` : rel),
    [wsNorm],
  );

  const loadStatus = useCallback(async () => {
    if (!workspace) return;
    setStatusLoading(true);
    try {
      if (!inTauri) {
        setStatusError("Tarayıcı modunda git komutları çalışmaz — masaüstü uygulamasında açın.");
        setChanges([]);
        return;
      }
      const res = await api.runCaptureProg("git", ["status", "--porcelain"], workspace);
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
      setStatusError(String(e));
      setChanges([]);
    } finally {
      setStatusLoading(false);
    }
  }, [workspace]);

  const loadNotes = useCallback(async () => {
    if (!notesPath || !inTauri) return;
    try {
      const text = await api.readTextFile(notesPath);
      setNotes(text);
      setSavedNotes(text);
    } catch {
      // Missing file is normal on first run: empty note, placeholder shows.
      setNotes("");
      setSavedNotes("");
    }
  }, [notesPath]);

  // (Re)load when the workspace changes; drop stale diff/notes state.
  useEffect(() => {
    setSelected(null);
    setDiffText("");
    setDiffError(null);
    setDiffLoading(false);
    setNotes("");
    setSavedNotes("");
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
      if (!inTauri) {
        setDiffLoading(false);
        setDiffError("Tarayıcı modunda git komutları çalışmaz — masaüstü uygulamasında açın.");
        return;
      }
      setDiffLoading(true);
      try {
        const res = await api.runCaptureProg("git", ["diff", "--", change.path], workspace);
        if (token !== diffToken.current) return; // superseded by a newer click
        if (res.code !== 0) {
          setDiffError(res.stderr.trim() || `git diff çıkış kodu ${res.code}`);
        } else {
          setDiffText(res.stdout);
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
    if (!notesPath) return;
    setSavingNotes(true);
    try {
      await api.writeTextFile(notesPath, notes);
      setSavedNotes(notes);
      pushConsole("Ekip notları kaydedildi");
    } catch (e) {
      pushConsole(`Ekip notları kaydedilemedi: ${String(e)}`);
    } finally {
      setSavingNotes(false);
    }
  }, [notesPath, notes, pushConsole]);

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
              title="Git durumunu yenile"
              disabled={statusLoading}
              style={{ ...btnBase, opacity: statusLoading ? 0.5 : 1 }}
              onMouseEnter={(e) => btnHover(e, true, "var(--btn-secondary-hover)", "var(--btn-secondary)")}
              onMouseLeave={(e) => btnHover(e, false, "var(--btn-secondary-hover)", "var(--btn-secondary)")}
              onClick={() => void loadStatus()}
            >
              <RefreshCw size={13} />
              Yenile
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
                    : "Bu dosyada çalışma ağacı (unstaged) farkı yok — değişiklik sahnelenmiş (staged) olabilir."}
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
          <button
            type="button"
            title="Notları kaydet"
            disabled={savingNotes}
            style={{
              ...btnBase,
              background: "var(--accent)",
              color: "#fff",
              opacity: savingNotes ? 0.5 : 1,
            }}
            onMouseEnter={(e) => btnHover(e, true, "var(--accent-hover)", "var(--accent)")}
            onMouseLeave={(e) => btnHover(e, false, "var(--accent-hover)", "var(--accent)")}
            onClick={() => void saveNotes()}
          >
            <Save size={13} />
            Notları kaydet
          </button>
        </div>
        <textarea
          value={notes}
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
