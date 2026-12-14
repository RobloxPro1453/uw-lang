#!/usr/bin/env python3
"""Verim (efficiency) log and analysis for UW work rounds — the project's own evolution loop.

Why: `cv round` measures "code lines" as output, but in this project the valuable output is closed roadmap
items, behaviour proven in the game ([DENEY]), compiler bugs found and fixed, and tests. Without the method
written down, "what raises efficiency" cannot be answered. This file is the measurement; the rule that uses it
is in .evrim/otonom/KARARNAMELER.md ("Verim döngüsü").

Data: .evrim/verim.jsonl (one JSON object per round, append-only). Report: .evrim/otonom/VERIM.md.

Commands (Python 3, run from the repo root):
  python py/verim.py kaydet --kota5s 11 --yontem probe,tek-akis --kapanan 1 --deney 2 --hata 1 \
      --test 7 [--belge 0] [--sahibi-bekleme 0] [--not "..."] [--tahmini]
      Records a round. Commits are counted from git since the previous record. --kota5s = points of the
      5-hour window this round used (get_usage before/after; add the windows if it crossed a reset).
  python py/verim.py analiz      Method comparison table + next experiment; writes .evrim/otonom/VERIM.md.
  python py/verim.py durum       Rounds since the last analysis; prints ANALIZ_ZAMANI when >= 4.

Score (output points; the weights are themselves a hypothesis — change them in an analysis, write why):
  closed roadmap item 3, game-proven behaviour 2, compiler bug found+fixed 2, 10 new tests 1,
  archived/cleaned doc 0.02 each (capped 3). verim = points / 5-hour-window points.
"""
import argparse
import datetime as dt
import json
import os
import subprocess
import sys
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(ROOT, ".evrim", "verim.jsonl")
REPORT = os.path.join(ROOT, ".evrim", "otonom", "VERIM.md")
WEIGHTS = {"kapanan": 3.0, "deney": 2.0, "hata": 2.0, "test": 0.1, "belge": 0.02}
BELGE_CAP = 3.0
ANALYSIS_EVERY = 4
LOCK_TIMEOUT_SEC = 30.0  # max wait for another kaydet's lock before failing loudly
LOCK_STALE_SEC = 15.0    # a lock older than this belongs to a crashed holder; break it

# Known methods (free tags are allowed too; list them so the analysis can say what was never tried).
METHODS = {
    "tek-akis": "Claude alone, one flow, CodeRabbit at the end",
    "alt-ajan-serit": "2-3 worktree subagents on disjoint files + Claude on the core",
    "alt-ajan-denetim": "read-only audit subagents (cheaper model) then Claude applies",
    "probe-dongusu": "tiny probe mod -> owner 2-minute game test -> [DENEY] -> next probe",
    "buyuk-paket": "many roadmap items in one round before any game test",
    "meclis": "council (cv council / Code Orange) before coding",
    "kucuk-adim-coderabbit": "CodeRabbit after every small step",
}


def load():
    if not os.path.exists(DATA):
        return []
    rows = []
    with open(DATA, encoding="utf-8") as f:
        for line in f:
            if line.strip():
                obj = json.loads(line)  # malformed JSON still raises: loud beats silent data loss
                if isinstance(obj, dict):  # a stray null/list line is not a record
                    rows.append(obj)
    return rows


def _acquire_lock():
    """Exclusive lock beside DATA (O_EXCL create), spun on by concurrent kaydet processes so two of
    them cannot load the same rows and mint the same tur. A lock left by a crashed holder is broken
    after LOCK_STALE_SEC; waiting longer than LOCK_TIMEOUT_SEC fails loudly instead of hanging."""
    path = DATA + ".lock"
    token = "%d %.6f" % (os.getpid(), time.time())
    deadline = time.time() + LOCK_TIMEOUT_SEC
    while True:
        try:
            fd = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY)
            break
        except FileExistsError:
            try:
                stale = time.time() - os.path.getmtime(path) > LOCK_STALE_SEC
            except OSError:
                continue  # released between the failed create and the stat; retry at once
            if stale:
                try:
                    os.unlink(path)  # crashed holder; the next O_EXCL create decides the new owner
                except OSError:
                    pass
                continue
            if time.time() >= deadline:
                raise SystemExit(f"verim: timed out after {LOCK_TIMEOUT_SEC:g}s waiting for lock {path}")
            time.sleep(0.05)
    os.write(fd, token.encode("utf-8"))
    return fd, path, token


def _release_lock(fd, path, token):
    try:
        os.close(fd)
    except OSError:
        pass
    try:
        with open(path, encoding="utf-8") as f:
            current = f.read()  # close before unlinking: Windows refuses to delete an open file
    except OSError:
        return
    if current == token:  # not ours any more (broken as stale): never delete the new owner's lock
        try:
            os.unlink(path)
        except OSError:
            pass


def _n(v):
    """Stored number -> non-negative float; missing/None/garbage/negative -> 0."""
    try:
        x = float(v)
    except (TypeError, ValueError):
        return 0.0
    return x if x > 0 else 0.0


def _methods(r):
    """Method tags of a row; a bare string is one tag, not one tag per character."""
    m = r.get("yontem")
    if isinstance(m, str):
        return [m] if m.strip() else ["(yok)"]
    if isinstance(m, (list, tuple)):
        ms = [str(x) for x in m if x is not None and str(x).strip()]
        return ms or ["(yok)"]
    return ["(yok)"]


def _md(s):
    """Cell text that cannot break a Markdown table row."""
    return str(s).replace("\r", " ").replace("\n", " ").replace("|", r"\|")


def git(*args):
    """Git output, or a loud failure. A broken git must never be recorded as "0 commits":
    that silently poisoned the round's puan/verim. kaydet therefore aborts (SystemExit,
    nothing written) instead of guessing the count."""
    try:
        return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout
    except FileNotFoundError as e:
        raise SystemExit(f"verim: git executable not found ({e}); refusing to record a round with unknown commit count")
    except subprocess.CalledProcessError as e:
        raise SystemExit(f"verim: git {' '.join(args)} failed (exit {e.returncode}): {(e.stderr or '').strip()}; "
                         "refusing to record a round with unknown commit count")


def score(entry):
    out = entry.get("cikti")
    out = out if isinstance(out, dict) else {}
    points = sum(WEIGHTS[k] * _n(out.get(k)) for k in ("kapanan", "deney", "hata", "test"))
    points += min(BELGE_CAP, WEIGHTS["belge"] * _n(out.get("belge")))
    return points


def efficiency(entry):
    spent = _n(entry.get("kota5s"))
    return score(entry) / spent if spent > 0 else 0.0


def cmd_kaydet(a):
    os.makedirs(os.path.dirname(DATA), exist_ok=True)  # the lock file lives beside DATA
    # load + tur minting + append under the lock: concurrent kaydet processes queue here
    # instead of reading the same rows and minting the same tur (analiz/durum stay lock-free).
    lock_fd, lock_path, lock_token = _acquire_lock()
    try:
        rows = [r for r in load() if not r.get("analiz")]  # analysis markers carry no round
        now = dt.datetime.now().astimezone().isoformat(timespec="seconds")
        since = rows[-1].get("son") if rows else None
        # the first record has no previous time: the whole history is not this round's
        commits = git("rev-list", "--count", "HEAD", f"--since={since}").strip() if since else "0"
        entry = {
            # max, not last-by-position: backfilled rows sit at EOF with an older tur
            # (real data already has tur 8,9 twice) — last+1 would mint a duplicate.
            "tur": int(max((_n(r.get("tur")) for r in rows), default=0)) + 1,
            "bas": since,
            "son": now,
            "kota5s": a.kota5s,
            "yontem": [m.strip() for m in a.yontem.split(",") if m.strip()],
            "cikti": {
                "kapanan": a.kapanan,
                "deney": a.deney,
                "hata": a.hata,
                "test": a.test,
                "belge": a.belge,
                "commit": int(commits or 0),
            },
            "sahibi_bekleme": a.sahibi_bekleme,
            "tahmini": a.tahmini,
            "not": a.not_,
        }
        with open(DATA, "a", encoding="utf-8") as f:
            f.write(json.dumps(entry, ensure_ascii=False) + "\n")
    finally:
        _release_lock(lock_fd, lock_path, lock_token)
    print(f"kaydedildi: tur {entry['tur']}, puan {score(entry):.1f}, verim {efficiency(entry):.2f} puan/kota-puanı")
    cmd_durum(None)


def since_analysis(rows):
    last = max((i for i, r in enumerate(rows) if r.get("analiz")), default=-1)
    return sum(1 for r in rows[last + 1:] if not r.get("analiz"))


def cmd_durum(_a):
    rows = load()
    n = since_analysis(rows)
    n_tur = sum(1 for r in rows if not r.get("analiz"))  # markers are not rounds
    print(f"tur: {n_tur}, son analizden beri: {n}")
    if n >= ANALYSIS_EVERY:
        print("ANALIZ_ZAMANI: python py/verim.py analiz  (KARARNAME 'Verim döngüsü')")


def cmd_analiz(_a):
    rows = [r for r in load() if not r.get("analiz")]
    if not rows:
        print("kayıt yok")
        return
    by = {}
    for r in rows:
        for m in _methods(r):
            by.setdefault(m, []).append(r)
    lines = [
        "# Verim analizi (py/verim.py üretir; elle düzenleme, gerekçe KARARNAMELER/DERSLER'e)",
        "",
        f"Tarih: {dt.date.today().isoformat()} · kayıt: {len(rows)} tur · puan ağırlıkları: {WEIGHTS} (belge tavanı {BELGE_CAP})",
        "",
        "## Yöntem başına (bir tur birden çok yöntem taşıyabilir: etkiler karışık, eğilim olarak oku)",
        "",
        "| Yöntem | Tur | Ort. verim (puan / 5s puanı) | Toplam kota5s | Toplam puan |",
        "|---|---|---|---|---|",
    ]
    stats = []
    for m, rs in by.items():
        spent = sum(_n(r.get("kota5s")) for r in rs)
        pts = sum(score(r) for r in rs)
        stats.append((pts / spent if spent else 0.0, m, len(rs), spent, pts))
    # efficiency first; ties alphabetical (tuple reverse-sort picked Z->A by accident)
    ordered = sorted(stats, key=lambda s: (-s[0], s[1]))
    for eff, m, n, spent, pts in ordered:
        lines.append(f"| {_md(m)} | {n} | {eff:.2f} | {spent:g} | {pts:.1f} |")
    lines += ["", "## Turlar", "", "| Tur | Son | Yöntem | kota5s | Puan | Verim | Not |", "|---|---|---|---|---|---|---|"]
    for r in rows:
        mark = " (tahmini)" if r.get("tahmini") else ""
        tur = r.get("tur")
        lines.append(
            f"| {tur if tur is not None else '?'} | {str(r.get('son') or '')[:16]} | {_md(', '.join(_methods(r)))} | {_n(r.get('kota5s')):g} | {score(r):.1f} | "
            f"{efficiency(r):.2f}{mark} | {_md(r.get('not') or '')} |"
        )
    tried = {m for m in by}
    untried = [f"`{m}` ({d})" for m, d in METHODS.items() if m not in tried]
    best = ordered[0] if ordered else None
    lines += ["", "## Sonuç ve sıradaki deneme", ""]
    if best:
        lines.append(f"- En verimli: **{best[1]}** ({best[0]:.2f}). Varsayılan yöntem bu olsun; kanıt zayıfsa (<3 tur) bir tur daha dene.")
    if untried:
        lines.append(f"- Hiç denenmeyen: {', '.join(untried)}. Bir sonraki 4 turdan birinde **yalnız birini** dene ve etiketle.")
    lines.append("- Ağırlıkları değiştirdiysen ya da yeni yöntem bulduysan gerekçesini tek satır DERSLER'e (`cv lesson`) yaz.")
    os.makedirs(os.path.dirname(REPORT), exist_ok=True)
    with open(REPORT, "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
    with open(DATA, "a", encoding="utf-8") as f:
        f.write(json.dumps({"analiz": dt.datetime.now().astimezone().isoformat(timespec="seconds")}) + "\n")
    print("\n".join(lines))


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")  # Windows consoles default to cp1254
    p =argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    k = sub.add_parser("kaydet")
    k.add_argument("--kota5s", type=float, required=True)
    k.add_argument("--yontem", required=True)
    for name in ("kapanan", "deney", "hata", "test", "belge", "sahibi-bekleme"):
        k.add_argument(f"--{name}", type=int, default=0)
    k.add_argument("--not", dest="not_", default="")
    k.add_argument("--tahmini", action="store_true", help="geriye dönük, ölçülmemiş kayıt")
    sub.add_parser("analiz")
    sub.add_parser("durum")
    a = p.parse_args(argv)
    if a.cmd == "kaydet":
        bad = [n for n, v in (("--kota5s", a.kota5s), ("--kapanan", a.kapanan), ("--deney", a.deney),
                              ("--hata", a.hata), ("--test", a.test), ("--belge", a.belge),
                              ("--sahibi-bekleme", a.sahibi_bekleme)) if v < 0]
        if bad:  # a negative measurement silently poisoned puan/verim and the analysis
            p.error("values must be >= 0: " + ", ".join(bad))
    {"kaydet": cmd_kaydet, "analiz": cmd_analiz, "durum": cmd_durum}[a.cmd](a)


if __name__ == "__main__":
    sys.exit(main())
