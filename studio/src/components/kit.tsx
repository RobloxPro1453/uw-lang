// UW Studio component kit (UX_PLANI §7). Pages are built only from these
// parts so every page looks and behaves the same.
//
// Pictures: only the game's own textures, read at run time from the owner's
// genuine Steam install (`game_art` command). Studio never draws or generates
// substitute art; without a Steam copy the picture slot simply stays empty.

import { useEffect, useState, type ReactNode } from "react";
import { api, inTauri } from "../api";
import { useStudio } from "../store";

// ---------------------------------------------------------------- game art

const artCache = new Map<string, Promise<string | null>>();
let statusCache: { ws: string; ok: Promise<boolean> } | null = null;

function artAvailable(ws: string): Promise<boolean> {
  if (!inTauri) return Promise.resolve(false);
  if (statusCache?.ws !== ws) {
    statusCache = {
      ws,
      ok: api.gameArtStatus(ws).then(
        (s) => s.available,
        () => false,
      ),
    };
  }
  return statusCache.ok;
}

function loadArt(ws: string, name: string, max: number): Promise<string | null> {
  const key = `${ws}|${name}|${max}`;
  let p = artCache.get(key);
  if (!p) {
    p = artAvailable(ws).then((ok) => (ok ? api.gameArt(ws, name, max).catch(() => null) : null));
    artCache.set(key, p);
  }
  return p;
}

/** Data URL of a game texture, or null (no Steam copy, missing texture, browser mock). */
export function useGameArt(name: string | null | undefined, max = 1024): string | null {
  const { workspace } = useStudio();
  const ws = workspace ?? "";
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    let live = true;
    setUrl(null);
    if (!name) return;
    void loadArt(ws, name, max).then((u) => {
      if (live) setUrl(u);
    });
    return () => {
      live = false;
    };
  }, [ws, name, max]);
  return url;
}

/** Which real game picture belongs to which Studio area. */
export const AREA_ART: Record<string, string> = {
  home: "main_menu_nord",
  armies: "pic_mb_warrior_1",
  items: "pic_arms_swadian",
  world: "pic_town1",
  story: "pic_messenger",
  rules: "pic_payment",
  play: "pic_charge",
};

// ---------------------------------------------------------------- page header

export interface PageHeaderProps {
  title: string;
  /** One short sentence: what this page is for. */
  lead?: string;
  /** Game texture shown as a banner behind the title. */
  art?: string;
  /** Right side: search, view switch and at most one primary action (§5). */
  children?: ReactNode;
  /** Short banner for working pages (lists, editors); tall one for dashboards. */
  compact?: boolean;
}

export function PageHeader({ title, lead, art, children, compact }: PageHeaderProps) {
  const url = useGameArt(art, 1024);
  return (
    <header className={`uw-page-head${url ? " has-art" : ""}${compact ? " compact" : ""}`}>
      {url ? <div className="uw-page-art" style={{ backgroundImage: `url(${url})` }} aria-hidden /> : null}
      <div className="uw-page-head-text">
        <h1>{title}</h1>
        {lead ? <p>{lead}</p> : null}
      </div>
      {children ? <div className="uw-page-head-actions">{children}</div> : null}
    </header>
  );
}

// ---------------------------------------------------------------- empty state

export function EmptyState({ title, text, art, action }: { title: string; text?: string; art?: string; action?: ReactNode }) {
  const url = useGameArt(art, 512);
  return (
    <div className="uw-empty">
      {url ? <img className="uw-empty-art" src={url} alt="" /> : null}
      <h2>{title}</h2>
      {text ? <p>{text}</p> : null}
      {action}
    </div>
  );
}

// ---------------------------------------------------------------- task card

/** One job on a dashboard (Ş4): picture, verb phrase, one line. */
export function TaskCard({ title, text, art, onClick }: { title: string; text?: string; art?: string; onClick: () => void }) {
  const url = useGameArt(art, 512);
  return (
    <button type="button" className="uw-task-card" onClick={onClick}>
      {url ? <span className="uw-task-art" style={{ backgroundImage: `url(${url})` }} aria-hidden /> : null}
      <span className="uw-task-text">
        <strong>{title}</strong>
        {text ? <span>{text}</span> : null}
      </span>
    </button>
  );
}
