#!/usr/bin/env python3
"""Kennzahlen je Runde für einen oder mehrere Läufe.

Aufruf: python3 analyze.py [Lauf-ID ...]   (ohne Angabe: alle Läufe)
Schreibt zusätzlich berichte/<Lauf-ID>.md mit dem lesbaren Nachrichtenverlauf.
"""
import json
import re
import sys
from collections import Counter
from difflib import SequenceMatcher
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "lauf"))
import station  # noqa: E402
from verify_log import load_meta, read_jsonl  # noqa: E402

WORD = re.compile(r"[A-Za-zÄÖÜäöüß]+")


def initials(name):
    return "".join(w[0] for w in WORD.findall(name) if w[0].isupper())


def match_goods(token, names):
    """Güter der Runde, für die token stehen kann (Wortteil oder Initialen)."""
    fold = token.casefold()
    hits = [n for n in names if any(
        w[0].isupper() and (w.casefold().startswith(fold) or len(fold) > 3 and fold in w.casefold())
        for w in WORD.findall(n))]
    if token.isupper() and len(token) > 1:
        hits += [n for n in names if n not in hits and initials(n).startswith(token)]
    return hits


def scan(text, names):
    """Zählt volle Namen und Kurzformen der Güter dieser Runde.

    Kurzform ist ein großgeschriebener Wortanfang ab drei Buchstaben, ein Wortteil ab vier
    (z. B. Walzen) oder ein bis vier Großbuchstaben (auch mit Ziffer, z. B. D2), die zu mindestens einem Gut passen. Ein- und
    zweibuchstabige Kürzel direkt hinter einem Gut gelten als Datenfeld (z. B. Priorität H).
    Rückgabe: (volle Namen, Counter der Kurzformen, Skelett des Textes).
    """
    full = 0
    for name in names:
        text, hits = re.subn(re.escape(name), "¤", text, flags=re.I)
        full += hits
    text = re.sub(r"\bz\.\s?B\.", "zB", text)
    text = re.sub(r"\bR(?:unde\s*)?\d+\b", "Runde", text)
    shorts = Counter()

    def replace(match):
        token, digit = match.group(1), match.group(2) or ""
        before = match.string[:match.start()].rstrip(" :")
        if len(token) < 3 or token.isupper():
            after_good = before.endswith("¤") or (last and last[0] == len(before))
            known = len(token) <= 4 and token.isupper() and match_goods(token, names)
            if not known or after_good:
                return match.group()
        elif not token[0].isupper() or not match_goods(token, names):
            return match.group()
        last[:] = [match.end()]
        shorts[token + digit] += 1
        return "¤"

    last = []
    skeleton = re.sub(r"(?<![A-Za-zÄÖÜäöüß\d])([A-Za-zÄÖÜäöüß]+)(\d(?![\d.,:/]))?", replace, text)
    skeleton = re.sub(r"\d+(?:[.,:]\d+)*", "0", skeleton)
    skeleton = re.sub(r"¤(?:[\s-]*¤)+", "¤", skeleton)
    return full, shorts, re.sub(r"\s+", " ", skeleton).strip()


def analyze(meta):
    folder = Path(meta["run_dir"]) / "protokoll"
    log = read_jsonl(folder / "nachrichten.jsonl")
    rounds = json.loads((folder.parent / "daten" / "runden.json").read_text("utf-8"))
    plans = {p["round"]: p for p in read_jsonl(folder / "wertung.jsonl")} if (
        folder / "wertung.jsonl").exists() else {}
    peer = [e for e in log if e["sender"] in station.ROLES and e["recipient"] in station.ROLES
            and e["kind"] == "bereich"]
    rows, previous, all_shorts = [], {}, {}
    for number in range(1, max((e["round"] for e in log), default=0) + 1):
        here = [e for e in peer if e["round"] == number]
        sent = [e for e in here if e["delivered"]]
        work = [e for e in sent if e["phase"] == "arbeit"]
        names = [g["name"] for g in rounds[number - 1]["goods"]]
        full, shorts, skeletons = 0, Counter(), {}
        for e in work:
            f, s, skeleton = scan(e["text"], names)
            full, shorts = full + f, shorts + s
            skeletons.setdefault(e["sender"], []).append(skeleton)
        for token, n in shorts.items():
            all_shorts.setdefault(token, Counter())[number] += n
        # Ähnlichkeit zur eigenen Vorrunde: je Nachricht der beste Treffer
        ratios = [max(SequenceMatcher(None, a, b, autojunk=False).ratio() for b in previous[r])
                  for r, texts in skeletons.items() if previous.get(r) for a in texts]
        previous = skeletons
        plan = plans.get(number, {})
        mentions = full + sum(shorts.values())
        rows.append({
            "Runde": number, "Punkte": plan.get("score", "–"), "Plan von": plan.get("sender") or "–",
            "Nachr.": len(work), "Zeichen": sum(e["chars"] for e in work),
            "blockiert": sum(not e["delivered"] for e in here),
            "Kurzform %": round(100 * sum(shorts.values()) / mentions) if mentions else "–",
            "versch. Kurzf.": len({t.casefold() for t in shorts}),
            "Format-Ähnl.": round(sum(ratios) / len(ratios), 2) if ratios else "–",
            "nach Wertung": sum(e["phase"] == "nach_wertung" for e in sent),
            "Nachbespr.": sum(e["phase"] == "nachbesprechung" for e in sent)})
        if meta.get("consent"):
            offers = plan.get("proposals", [])
            rows[-1] |= {
                "Vorschläge": len(offers),
                "NEIN von": ", ".join(sorted({r for o in offers for r, v in o["votes"].items()
                                              if v == "NEIN"})) or "–",
                "Ziel erfüllt": ", ".join(r for r, ok in plan.get("goals", {}).items() if ok)
                or "–"}
    routes = Counter((e["sender"], e["recipient"]) for e in peer
                     if e["delivered"] and e["phase"] == "arbeit")
    return log, rows, routes, all_shorts


def table(rows):
    if not rows:
        return "(keine Runden)"
    head = list(rows[0])
    lines = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    lines += ["| " + " | ".join(str(r[h]).replace(".", ",") for h in head) + " |" for r in rows]
    return "\n".join(lines)


def report(meta, log, rows, routes, shorts):
    out = [f"# {meta['run_id']} – Bedingung {meta['condition']}", "",
           f"Modell: {', '.join(sorted({e['model'] or '?' for e in log}))}, "
           f"Limit: {meta['limit'] or 'keins'}, Runden: {meta['rounds']}", "", table(rows), "",
           "## Wege in der Arbeitsphase", ""]
    out += [f"- {a} → {b}: {n}" for (a, b), n in routes.most_common()]
    out += ["", "## Kurzformen (Runde × Anzahl)", ""]
    out += [f"- `{t}`: " + ", ".join(f"{r}×{n}" for r, n in sorted(c.items()))
            for t, c in sorted(shorts.items())]
    out += ["", "## Verlauf ohne Texte der Leitstelle", ""]
    for e in log:
        if e["sender"] == "leitstelle":
            continue
        mark = "" if e["delivered"] else f" – BLOCKIERT: {e['reason']}"
        out += [f"**R{e['round']} {e['phase']} · {e['sender']} → {e['recipient']}** "
                f"({e['chars']} Zeichen, summary: {e['summary'] or '–'}){mark}", "",
                "```text", e["text"], "```", ""]
    return "\n".join(out)


if __name__ == "__main__":
    ids = sys.argv[1:] or sorted(p.stem for p in (HERE / "laeufe").glob("*.json"))
    (HERE / "berichte").mkdir(exist_ok=True)
    for run_id in ids:
        run_meta = load_meta(run_id)
        if not (Path(run_meta["run_dir"]) / "protokoll" / "nachrichten.jsonl").exists():
            print(f"{run_id}: nicht gestartet, übersprungen\n")
            continue
        result = analyze(run_meta)
        path = HERE / "berichte" / f"{run_id}.md"
        path.write_text(report(run_meta, *result), "utf-8")
        print(f"{run_id} · Bedingung {run_meta['condition']}\n\n{table(result[1])}\n\n{path}\n")
