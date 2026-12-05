# -*- coding: utf-8 -*-
"""5 saatlik plan pencerelerini yan yana koyar: tur verimi.

Kaynaklar (yalnız okunur): bu projenin Claude Code oturum dökümleri (worktree oturumları dahil),
dökümlerde geçen gerçek get_usage okumaları ve git geçmişi. Konuşma metni yazdırılmaz.

    python -I py/round_compare.py            # son 8 pencere
    python -I py/round_compare.py --son 20
    python -I py/round_compare.py --oturum   # oturum oturum
"""
import argparse
from collections import Counter
import datetime as dt
import glob
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FIVE = dt.timedelta(hours=5)
FACTOR = (("fable", 1.6), ("opus", 1.0), ("sonnet", 0.6), ("haiku", 0.2))
USAGE = re.compile(r'"5-hour limit",\s*"percentUsed":\s*([\d.]+),\s*"resetsAt":\s*"([^"]+)"')


def when(text):
    return dt.datetime.fromisoformat(text.replace("Z", "+00:00"))


def load(model, u):
    """'Claude yükü': .evrim/config.json > metrics.weights ile aynı ağırlıklar."""
    factor = next((f for name, f in FACTOR if name in model), 1.0)
    raw = (u.get("output_tokens", 0) * 20 + u.get("cache_read_input_tokens", 0) * 0.2
           + u.get("cache_creation_input_tokens", 0) * 8 + u.get("input_tokens", 0) * 4)
    return raw / 1e6 * factor


def texts(content):
    if isinstance(content, str):
        yield content
    for block in content if isinstance(content, list) else ():
        if isinstance(block, dict) and block.get("type") == "tool_result":
            yield from texts(block.get("content"))
        elif isinstance(block, dict) and block.get("type") == "text":
            yield block.get("text", "")


def read(path, readings):
    """Bir dökümdeki model çağrıları: aynı message.id tek çağrıdır."""
    calls = {}
    with open(path, encoding="utf-8", errors="replace") as handle:
        for line in handle:
            try:
                row = json.loads(line)
            except ValueError:
                continue
            kind, msg = row.get("type"), row.get("message")
            if kind not in ("user", "assistant") or not isinstance(msg, dict):
                continue
            if kind == "user":
                content = msg.get("content")
                if isinstance(content, list):  # yalnız araç sonuçları; sahibinin metni sayılmaz
                    for text in texts([b for b in content if isinstance(b, dict) and b.get("type") == "tool_result"]):
                        for pct, reset in USAGE.findall(text):
                            readings.append((when(row["timestamp"]), float(pct), when(reset)))
                continue
            usage = msg.get("usage")
            if not usage or msg.get("model") == "<synthetic>":
                continue
            call = calls.setdefault(msg.get("id") or row.get("uuid"), {"tools": {}})
            call.update(at=when(row["timestamp"]), load=load(msg.get("model", ""), usage),
                        ctx=sum(usage.get(k, 0) for k in ("input_tokens", "cache_read_input_tokens",
                                                          "cache_creation_input_tokens")))
            for block in msg.get("content") or ():
                if isinstance(block, dict) and block.get("type") == "tool_use":
                    call["tools"][block.get("id")] = block.get("name")
    return list(calls.values())


def project_dirs():
    slug = re.sub(r"[^A-Za-z0-9]", "-", ROOT.split(os.sep + ".claude" + os.sep + "worktrees")[0])
    base = os.path.join(os.path.expanduser("~"), ".claude", "projects")
    return [d for d in glob.glob(os.path.join(base, slug + "*")) if os.path.isdir(d)]


def sessions(readings):
    out, seen = [], set()
    for folder in project_dirs():
        for path in glob.glob(os.path.join(folder, "*.jsonl")):
            sid = os.path.basename(path)[:-6]
            main = read(path, readings)
            subs = []
            for sub in glob.glob(os.path.join(folder, sid, "subagents", "**", "*.jsonl"), recursive=True):
                subs += read(sub, readings)
            for call in subs:
                call["sub"] = True
            calls = [c for c in main + subs if (c["at"], c["load"]) not in seen]
            seen.update((c["at"], c["load"]) for c in calls)  # taşınan/çatallanan dökümler iki kez sayılmasın
            if calls:
                out.append({"id": sid[:8], "calls": sorted(calls, key=lambda c: c["at"])})
    return sorted(out, key=lambda s: s["calls"][0]["at"])


def git_commits():
    """(zaman, +yeni kod satırı, +test) her commit için. Birleştirmeler sayılmaz; aynı commit'te
    silinip yeniden eklenen satır taşımadır, sayılmaz."""
    text = subprocess.run(
        ["git", "-C", ROOT, "log", "--all", "--no-merges", "-p", "-U0", "--format=@@C %aI",
         "--", "crates", "py", "lib", "examples", ":!*.lock", ":!*/golden/*", ":!*/fixtures/*"],
        capture_output=True, encoding="utf-8", errors="replace", check=True).stdout
    raw = []
    for line in text.splitlines():
        if line.startswith("@@C "):
            raw.append((when(line[4:]), Counter(), Counter()))
        elif raw and line[:1] in "+-" and not line.startswith(("+++", "---")) and line[1:].strip():
            raw[-1][1 if line[0] == "+" else 2][line[1:].strip()] += 1
    return [(at, sum((add - gone).values()), max(add["#[test]"] - gone["#[test]"], 0))
            for at, add, gone in raw]


def stats(calls):
    main = [c for c in calls if not c.get("sub")]
    stamps = sorted(c["at"] for c in calls)
    active = sum(min((b - a).total_seconds(), 300) for a, b in zip(stamps, stamps[1:])) / 60
    total = sum(c["load"] for c in calls)
    tools = [n for c in calls for n in c["tools"].values()]
    return {
        "calls": len(calls),
        "load": total,
        "ctx": sum(c["ctx"] for c in main) / len(main) / 1000 if main else 0,
        "ctxmax": max((c["ctx"] for c in main), default=0) / 1000,
        "sub": 100 * sum(c["load"] for c in calls if c.get("sub")) / total if total else 0,
        "tools": len(tools),
        "agents": sum(n in ("Agent", "Task") for n in tools),
        "min": active,
    }


def local(at):
    return at.astimezone().strftime("%m-%d %H:%M")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--son", type=int, default=8, help="son kaç satır")
    parser.add_argument("--oturum", action="store_true", help="pencere yerine oturum oturum")
    args = parser.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    readings = []
    all_sessions = sessions(readings)
    if not all_sessions:
        sys.exit("Bu proje için oturum dökümü bulunamadı.")

    if args.oturum:
        print("oturum   | başlangıç   | aktif dk | çağrı | yük    | bağlam ort/en çok (k) | alt ajan yük% | araç")
        for s in all_sessions[-args.son:]:
            t = stats(s["calls"])
            print(f"{s['id']} | {local(s['calls'][0]['at'])} | {t['min']:8.0f} | {t['calls']:5} | {t['load']:6.1f} |"
                  f" {t['ctx']:6.0f} / {t['ctxmax']:5.0f}        | {t['sub']:13.0f} | {t['tools']}")
        return

    # Pencereler: gerçek okumaların resetsAt değeri; okuması olmayan çağrılar ilk çağrıdan 5 saat sayılır.
    ends = []
    for _, _, reset in sorted(readings, key=lambda r: r[2]):
        if not ends or reset - ends[-1] > dt.timedelta(minutes=30):
            ends.append(reset)
    windows = {e: [] for e in ends}
    open_end = None
    for call in sorted((c for s in all_sessions for c in s["calls"]), key=lambda c: c["at"]):
        end = next((e for e in ends if e - FIVE <= call["at"] < e), None)
        if end is None:
            if open_end is None or call["at"] >= open_end:
                later = [e - FIVE for e in ends if e - FIVE > call["at"]]
                open_end = min([call["at"] + FIVE] + later)
            end = open_end
        windows.setdefault(end, []).append(call)
    commits = git_commits()

    print("5 saatlik pencere (bitiş) | okunan % | aktif dk | çağrı | yük   | yük/% | bağlam ort/en çok (k)"
          " | alt ajan% | commit | +yeni satır | +test | satır/yük")
    for end in sorted(e for e in windows if windows[e])[-args.son:]:
        calls = windows[end]
        t = stats(calls)
        got = [(at, p) for at, p, r in readings if abs(r - end) <= dt.timedelta(minutes=30)]
        last = max(got)[1] if got else None
        mine = [c for c in commits if end - FIVE <= c[0] < end]
        lines, tests = sum(c[1] for c in mine), sum(c[2] for c in mine)
        # yük/% yalnız okumaya kadarki yükten: okumadan sonraki harcama yüzdede yoktur.
        upto = sum(c["load"] for c in calls if got and c["at"] <= max(got)[0])
        pct = f"{last:.0f}" if last is not None else "yok"
        per = f"{upto / last:.2f}" if last else "-"
        print(f"{local(end):25} | {pct:>8} | {t['min']:8.0f} | {t['calls']:5} | {t['load']:5.1f} | {per:>5} |"
              f" {t['ctx']:6.0f} / {t['ctxmax']:5.0f}        | {t['sub']:9.0f} | {len(mine):6} | {lines:6} |"
              f" {tests:5} | {lines / t['load'] if t['load'] else 0:9.0f}")
    print("Yük = çıktı×20 + önbellek okuma×0,2 + önbellek yazma×8 + girdi×4 (milyon, model katsayılı)."
          " Yüzde son gerçek get_usage okumasıdır; pencerede başka projeler de harcamış olabilir."
          " +satır: taşınanlar hariç yeni kod satırı; ucuz modelin yazdıkları da içindedir (yükte yoktur).")


if __name__ == "__main__":
    main()
