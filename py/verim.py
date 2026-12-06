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

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DATA = os.path.join(ROOT, ".evrim", "verim.jsonl")
REPORT = os.path.join(ROOT, ".evrim", "otonom", "VERIM.md")
WEIGHTS = {"kapanan": 3.0, "deney": 2.0, "hata": 2.0, "test": 0.1, "belge": 0.02}
BELGE_CAP = 3.0
ANALYSIS_EVERY = 4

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
    with open(DATA, encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def git(*args):
    try:
        return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError):
        return ""


def score(entry):
    out = entry.get("cikti", {})
    points = sum(WEIGHTS[k] * out.get(k, 0) for k in ("kapanan", "deney", "hata", "test"))
    points += min(BELGE_CAP, WEIGHTS["belge"] * out.get("belge", 0))
    return points


def efficiency(entry):
    spent = entry.get("kota5s") or 0
    return score(entry) / spent if spent > 0 else 0.0


def cmd_kaydet(a):
    rows = [r for r in load() if not r.get("analiz")]  # analysis markers carry no round
    now = dt.datetime.now().astimezone().isoformat(timespec="seconds")
    since = rows[-1]["son"] if rows else None
    # the first record has no previous time: the whole history is not this round's
    commits = git("rev-list", "--count", "HEAD", f"--since={since}").strip() if since else "0"
    entry = {
        "tur": (rows[-1]["tur"] + 1) if rows else 1,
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
    os.makedirs(os.path.dirname(DATA), exist_ok=True)
    with open(DATA, "a", encoding="utf-8") as f:
        f.write(json.dumps(entry, ensure_ascii=False) + "\n")
    print(f"kaydedildi: tur {entry['tur']}, puan {score(entry):.1f}, verim {efficiency(entry):.2f} puan/kota-puanı")
    cmd_durum(None)


def since_analysis(rows):
    last = max((i for i, r in enumerate(rows) if r.get("analiz")), default=-1)
    return len(rows) - 1 - last


def cmd_durum(_a):
    rows = load()
    n = since_analysis(rows)
    print(f"tur: {len(rows)}, son analizden beri: {n}")
    if n >= ANALYSIS_EVERY:
        print("ANALIZ_ZAMANI: python py/verim.py analiz  (KARARNAME 'Verim döngüsü')")


def cmd_analiz(_a):
    rows = [r for r in load() if not r.get("analiz")]
    if not rows:
        print("kayıt yok")
        return
    by = {}
    for r in rows:
        for m in r["yontem"] or ["(yok)"]:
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
        spent = sum(r.get("kota5s") or 0 for r in rs)
        pts = sum(score(r) for r in rs)
        stats.append((pts / spent if spent else 0.0, m, len(rs), spent, pts))
    for eff, m, n, spent, pts in sorted(stats, reverse=True):
        lines.append(f"| {m} | {n} | {eff:.2f} | {spent:g} | {pts:.1f} |")
    lines += ["", "## Turlar", "", "| Tur | Son | Yöntem | kota5s | Puan | Verim | Not |", "|---|---|---|---|---|---|---|"]
    for r in rows:
        mark = " (tahmini)" if r.get("tahmini") else ""
        lines.append(
            f"| {r['tur']} | {r['son'][:16]} | {', '.join(r['yontem'])} | {r.get('kota5s')} | {score(r):.1f} | "
            f"{efficiency(r):.2f}{mark} | {r.get('not', '')} |"
        )
    tried = {m for m in by}
    untried = [f"`{m}` ({d})" for m, d in METHODS.items() if m not in tried]
    best = sorted(stats, reverse=True)[0] if stats else None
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
    {"kaydet": cmd_kaydet, "analiz": cmd_analiz, "durum": cmd_durum}[a.cmd](a)


if __name__ == "__main__":
    sys.exit(main())
