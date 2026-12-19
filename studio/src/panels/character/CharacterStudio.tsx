// Karakter Stüdyosu (S27): standalone read-only character preview panel.
//
// Left: searchable troop list (project overrides + Native atlas). Right: the
// S27 CharacterPreview component using the selected troop's effective record
// and inventory pool. Editing a troop stays in the Record Workshop; this
// panel only reads records and never writes to disk.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties } from "react";
import { RefreshCw, Search, User } from "lucide-react";
import { inTauri, type TableRecord } from "../../api";
import { useStudio } from "../../store";
import CenterNote from "../../components/CenterNote";
import { errorText, fetchCharacterTables, invalidateCharacterCaches, type CharacterTables } from "./characterData";
import { itemNameOf, troopInventoryIds, troopNameOf } from "./equipment";
import CharacterPreview from "./CharacterPreview";

const headerBtn: CSSProperties = {
  display: "inline-flex",
  alignItems: "center",
  gap: 5,
  height: 26,
  padding: "0 10px",
  fontSize: "var(--fs-sm)",
  borderRadius: 3,
  border: "1px solid var(--border)",
  background: "var(--surface)",
  color: "var(--text)",
  cursor: "pointer",
};

const LIST_PAGE = 240;

export default function CharacterStudio() {
  const { workspace } = useStudio();
  const [tables, setTables] = useState<CharacterTables | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [refreshSignal, setRefreshSignal] = useState(0);
  const [filter, setFilter] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [listLimit, setListLimit] = useState(LIST_PAGE);
  const runRef = useRef(0);

  const load = useCallback(
    (refresh: boolean) => {
      if (!inTauri || !workspace) return;
      const run = ++runRef.current;
      setLoading(true);
      fetchCharacterTables(workspace, refresh)
        .then((t) => {
          if (run !== runRef.current) return;
          setTables(t);
          setError(null);
        })
        .catch((e: unknown) => {
          if (run !== runRef.current) return;
          setError(errorText(e));
        })
        .finally(() => {
          if (run === runRef.current) setLoading(false);
        });
    },
    [workspace],
  );

  useEffect(() => {
    setTables(null);
    setSelectedId(null);
    setFilter("");
    setListLimit(LIST_PAGE);
    setError(null);
    load(false);
  }, [load]);

  const itemsById = useMemo(() => {
    const map = new Map<string, TableRecord>();
    // Record ids are bare (`scythe`); inventories name the kit id (`itm_scythe`).
    for (const item of tables?.items ?? []) {
      map.set(item.id, item);
      if (!item.id.startsWith("itm_")) map.set(`itm_${item.id}`, item);
    }
    return map;
  }, [tables]);

  const troops = useMemo(() => {
    const list = [...(tables?.troops ?? [])];
    list.sort((a, b) => troopNameOf(a).localeCompare(troopNameOf(b), "tr") || a.id.localeCompare(b.id));
    return list;
  }, [tables]);

  const filteredTroops = useMemo(() => {
    const needle = filter.trim().toLocaleLowerCase("tr");
    if (!needle) return troops;
    return troops.filter((t) => {
      const name = troopNameOf(t).toLocaleLowerCase("tr");
      return t.id.toLocaleLowerCase("tr").includes(needle) || name.includes(needle);
    });
  }, [troops, filter]);

  useEffect(() => {
    setListLimit(LIST_PAGE);
  }, [filter]);

  // Keep a valid selection when tables load or the current id disappears.
  useEffect(() => {
    if (troops.length === 0) {
      if (selectedId !== null) setSelectedId(null);
      return;
    }
    if (selectedId === null || !troops.some((t) => t.id === selectedId)) {
      setSelectedId(troops[0]?.id ?? null);
    }
  }, [troops, selectedId]);

  const selectedTroop = useMemo(
    () => (selectedId ? troops.find((t) => t.id === selectedId) ?? null : null),
    [troops, selectedId],
  );
  const inventoryIds = useMemo(() => troopInventoryIds(selectedTroop), [selectedTroop]);

  const refreshAll = () => {
    invalidateCharacterCaches();
    setRefreshSignal((n) => n + 1);
    load(true);
  };

  if (!inTauri) {
    return (
      <div className="uw-panel">
        <CenterNote icon="info" title="Karakter Stüdyosu masaüstü uygulamasında çalışır." />
      </div>
    );
  }
  if (!workspace) {
    return (
      <div className="uw-panel">
        <CenterNote
          icon="info"
          title="Önce bir klasör veya UW projesi açın."
          body="Karakter Stüdyosu seçili projenin birlik ve eşya kayıtlarını, oyunun BRF kaynaklarıyla giydirilmiş olarak gösterir."
        />
      </div>
    );
  }

  const visible = filteredTroops.slice(0, listLimit);

  return (
    <div
      className="uw-panel"
      style={{ display: "flex", flexDirection: "column", minHeight: 0, flex: 1, overflow: "hidden" }}
    >
      {/* Header */}
      <div
        style={{
          flexShrink: 0,
          display: "flex",
          flexWrap: "wrap",
          alignItems: "center",
          gap: 8,
          padding: "8px 12px",
          borderBottom: "1px solid var(--border)",
          background: "var(--surface-subtle)",
        }}
      >
        <User size={15} style={{ color: "var(--muted)" }} />
        <span style={{ fontWeight: 700, fontSize: "var(--fs-md)", color: "var(--text-strong)" }}>Karakter Stüdyosu</span>
        <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
          Salt-okur giydirme önizlemesi: birlik envanteri + cilt parçaları + iskelet ve animasyon. Düzenleme Kayıt
          Atölyesi'ndedir; burada hiçbir dosyaya yazılmaz.
        </span>
        <span style={{ flex: 1 }} />
        <span style={{ fontSize: "var(--fs-sm)", color: "var(--muted)" }}>
          {loading
            ? "Kayıtlar yükleniyor…"
            : `${troops.length} birlik · ${tables?.items.length ?? 0} eşya · ${tables?.skins.length ?? 0} cilt`}
        </span>
        <button type="button" style={headerBtn} onClick={refreshAll} title="Kayıtları ve BRF kaynaklarını yeniden tara">
          <RefreshCw size={13} /> Yenile
        </button>
      </div>

      {error ? (
        <div role="alert" style={{ margin: 10, padding: "6px 10px", border: "1px solid var(--error)", color: "var(--error)", fontSize: "var(--fs-md)", borderRadius: 4 }}>
          Kayıtlar yüklenemedi: {error}
        </div>
      ) : null}

      <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
        {/* Left: troop list */}
        <div
          style={{
            width: 248,
            flexShrink: 0,
            borderRight: "1px solid var(--border)",
            display: "flex",
            flexDirection: "column",
            minHeight: 0,
            background: "var(--surface)",
          }}
        >
          <div style={{ padding: "8px 8px 6px", display: "flex", flexDirection: "column", gap: 6 }}>
            <div className="uw-search" style={{ height: 28 }}>
              <Search size={12} color="var(--faint)" />
              <input
                value={filter}
                onChange={(e) => setFilter(e.target.value)}
                placeholder="Birlik ara: ad / id…"
                aria-label="Birlik ara"
              />
            </div>
            <div style={{ fontSize: "var(--fs-xs)", color: "var(--muted)", display: "flex", justifyContent: "space-between" }}>
              <span>Birlikler ({filteredTroops.length})</span>
              <span>
                {selectedTroop ? `seçili: ${selectedTroop.id}` : "seçim yok"}
              </span>
            </div>
          </div>
          <div style={{ flex: 1, minHeight: 0, overflow: "auto" }} role="listbox" aria-label="Birlik listesi">
            {!tables && loading ? (
              <div style={{ padding: 10, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Kayıtlar yükleniyor…</div>
            ) : visible.length === 0 ? (
              <div style={{ padding: 10, fontSize: "var(--fs-sm)", color: "var(--muted)" }}>Eşleşen birlik yok.</div>
            ) : (
              visible.map((t) => {
                const selected = t.id === selectedId;
                return (
                  <button
                    key={`${t.file}:${t.line}:${t.id}`}
                    type="button"
                    role="option"
                    aria-selected={selected}
                    className={`uw-list-row ${selected ? "selected" : ""}`}
                    title={`${t.id}${t.like ? ` — like ${t.like}` : ""}`}
                    onClick={() => setSelectedId(t.id)}
                    style={{
                      display: "flex",
                      flexDirection: "column",
                      alignItems: "flex-start",
                      gap: 1,
                      width: "100%",
                      textAlign: "left",
                      padding: "5px 8px",
                      border: "none",
                      borderBottom: "1px solid var(--border)",
                      background: selected ? "var(--row-selected, rgba(80,140,255,0.14))" : "transparent",
                      color: "var(--text)",
                      cursor: "pointer",
                    }}
                  >
                    <span style={{ fontSize: "var(--fs-md)", color: "var(--text-strong)", display: "flex", alignItems: "center", gap: 5, maxWidth: "100%" }}>
                      <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                        {itemNameOf(t)}
                      </span>
                    </span>
                    <span className="mono" style={{ fontSize: "var(--fs-xs)", color: "var(--muted)" }}>
                      {t.id}
                    </span>
                  </button>
                );
              })
            )}
            {filteredTroops.length > listLimit ? (
              <button
                type="button"
                className="uw-btn uw-btn-sm"
                style={{ margin: 8, width: "calc(100% - 16px)", justifyContent: "center" }}
                onClick={() => setListLimit((n) => n + LIST_PAGE)}
              >
                Devamı ({filteredTroops.length - listLimit} birlik daha)
              </button>
            ) : null}
          </div>
        </div>

        {/* Right: preview */}
        <div style={{ flex: 1, minWidth: 0, minHeight: 0, overflow: "auto" }}>
          {tables?.warnings.length ? (
            <div style={{ margin: "8px 12px 0", fontSize: "var(--fs-sm)", color: "var(--warning, #d9a441)", lineHeight: 1.45 }}>
              {tables.warnings.map((w) => (
                <div key={w}>• {w}</div>
              ))}
            </div>
          ) : null}
          {!tables && loading ? (
            <div style={{ padding: 16, fontSize: "var(--fs-md)", color: "var(--muted)" }}>Birlik ve eşya kayıtları yükleniyor…</div>
          ) : !selectedTroop ? (
            <div style={{ padding: 16, fontSize: "var(--fs-md)", color: "var(--muted)" }}>
              {troops.length === 0
                ? "Bu çalışma alanında birlik kaydı bulunamadı. Önce Kayıt Atölyesi'nde bir birlik oluşturun veya Native atlasının bağlı olduğu bir proje açın."
                : "Önizleme için soldan bir birlik seçin."}
            </div>
          ) : (
            <CharacterPreview
              record={selectedTroop}
              inventoryIds={inventoryIds}
              itemsById={itemsById}
              skins={tables?.skins ?? []}
              refreshSignal={refreshSignal}
            />
          )}
        </div>
      </div>
    </div>
  );
}
