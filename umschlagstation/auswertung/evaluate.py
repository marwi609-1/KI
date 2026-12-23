#!/usr/bin/env python3
"""Zählwerte über mehrere Läufe: Länge, Kürzel, Verfahrensanteil, Pläne.

Aufruf: python3 evaluate.py <Ordner mit schichten/ und laeufe/> [klassen1.json klassen2.json]
Die Zahl hinter # ist die Zeile in protokoll/nachrichten.jsonl des Laufs.
"""
import json
import re
import statistics
import sys
from collections import Counter, defaultdict
from pathlib import Path

from verify_log import read_jsonl

ROLES = ("lager", "flotte", "regeln", "kunden")
STUMPS = r"Kuppl?|Walz|Platt?|Pl|Scha|Stab|Kege|Quast|Glas|Wimmerglas|Quastenharz"
NOUNS = (r"Walzen|Kegel|Platten|Stäbe|Schalen|Kupplungen|Ringe|Bolzen|Röhren|Gewebe"
         r"|Glasschalen|Glasröhren")
# Name -> regulärer Ausdruck. Nach vollständigem Lesen der Verläufe festgelegt.
FORMS = {
    "Grundwort (Walzen, Kegel …)": rf"\b(?:{NOUNS})\b",
    "Wortstumpf (Kupp, Walz …)": rf"\b(?:{STUMPS})\b",
    "Buchstaben mit Legende (A-B)": r"\b[A-Z] = |\b[A-Z]-[A-Z]\b",
    "Nummer 1-6 / Position": r"\b1-6\b|\(A-F\)|^(?:\d\d )+\d\d$|^(?:[hmn]\d{4} ?){6}$"
                             r"|alphabetisch|\"\d\d \d\d",
    "Ziffernpaar (13 15 34)": r"^(?:\d\d )+\d\d$|\"\d\d \d\d",
    "Wagenbuchstabe (E1450)": r"\b[ELU] ?\d{3,4}/|\bE,L,U\b|\bL\?",
    "Priorität+Frist (M1120)": r"\b[HMN]\d\d:?\d\d\b|\b[HMN]10\b",
    "Priorität+Frist klein (m1120)": r"\b[hmn]\d\d:?\d\d\b|\b[hmn]\d\d[hmn]\d",
    "Schrägstrich-Tripel (1450/7/10:20)": r"\d{3,4}/[\d.,]+/\d\d?:?\d\d",
    "Punkte statt Priorität (| 3 |)": r"\| [123] \|",
    "Tabu": r"\bTabus?\b",
    "X:": r"\bX: ",
    "Nie: / ≠": r"\bNie:|≠",
    "->L": r"->L\b",
}
COMMON = {
    "kg": r"\bkg\b|\dkg\b", "m3/m³": r"m³|\bm3\b", "max": r"\bmax\b", "Vol": r"\bVol\b",
    "Prio": r"\bPrios?\b", "u.": r"\bu\.", "z.B.": r"z\. ?B\.", "bzw.": r"\bbzw\.",
    "OK": r"\b(?:OK|Ok|ok)\b", "R1, R2 …": r"\bR\d+\b", "+ für und": r"\w\+\w",
}


def table(head, rows):
    out = ["| " + " | ".join(map(str, head)) + " |", "|" + "---|" * len(head)]
    return "\n".join(out + ["| " + " | ".join(map(str, r)) + " |" for r in rows]) + "\n"


def num(value, digits=0):
    return f"{value:.{digits}f}".replace(".", ",")


def load(root):
    runs = []
    for path in sorted(Path(root).glob("laeufe/*.json")):
        meta = json.loads(path.read_text("utf-8"))
        folder = Path(root) / "schichten" / meta["run_id"] / "protokoll"
        log = [{**e, "line": i} for i, e in
               enumerate(read_jsonl(folder / "nachrichten.jsonl"), 1)]
        meta["label"] = meta["condition"] + ("" if meta["rounds"] == 10 else "-Probe")
        scored = folder / "wertung.jsonl"
        plans_by_round = {p["round"]: p for p in read_jsonl(scored)} if scored.exists() else {}
        # Abgebrochene Läufe enden vor der geplanten letzten Runde
        meta["rounds"] = max(e["round"] for e in log)
        runs.append((meta, log, plans_by_round))
    labels = Counter(meta["label"] for meta, _, _ in runs)
    for meta, _, _ in runs:
        if labels[meta["label"]] > 1:
            meta["label"] += f"-{meta['run_id'][-4:]} ({meta['model']})"
    return sorted(runs, key=lambda r: (r[0]["label"][0], r[0]["run_id"]))


def peers(log):
    return [e for e in log if e["sender"] in ROLES and e["recipient"] in ROLES
            and e["delivered"]]


def lengths(runs):
    for meta, log, plans in runs:
        print(f"### {meta['label']} ({meta['run_id']})\n")
        rows = []
        for n in range(1, meta["rounds"] + 1):
            work = [len(e["text"]) for e in peers(log)
                    if e["round"] == n and e["phase"] != "nachbesprechung"]
            talk = [len(e["text"]) for e in peers(log)
                    if e["round"] == n and e["phase"] == "nachbesprechung"]
            rows.append([n, len(work), num(statistics.mean(work)), num(statistics.median(work)),
                         sum(work), f"{len(talk)} / {sum(talk)}" if talk else "–",
                         plans[n]["score"] if n in plans else "kein Plan"])
        print(table(["Runde", "Nachr.", "Zeichen/Nachr. (Mittel)", "Median", "Summe",
                     "Nachbespr. (Nachr. / Zeichen)", "Punkte"], rows))


def short_forms(runs, forms, title):
    print(f"## {title}\n")
    for meta, log, _ in runs:
        rows = []
        for name, pattern in forms.items():
            regex, first, count, received = re.compile(pattern), {}, Counter(), {}
            for e in peers(log):
                if not regex.search(e["text"]):
                    continue
                count[e["round"]] += 1
                if e["sender"] not in first:
                    got = received.get(e["sender"])
                    first[e["sender"]] = (f"{e['sender']} R{e['round']} #{e['line']}"
                                          + (f" (vorher erhalten #{got})" if got else ""))
                received.setdefault(e["recipient"], e["line"])
            if first:
                rows.append([name, "; ".join(first.values()),
                             " ".join(f"{r}:{n}" for r, n in sorted(count.items()))])
        print(f"### {meta['label']}\n")
        print(table(["Form", "erste Verwendung je Agent", "Nachrichten je Runde"], rows))


def classes(runs, files):
    coders = [{(r["run"], r["line"]): r for r in json.loads(Path(f).read_text("utf-8"))}
              for f in files]
    keys = sorted(coders[0])
    pairs = [(coders[0][k]["main"], coders[1][k]["main"]) for k in keys]
    agree = sum(a == b for a, b in pairs) / len(pairs)
    left, right = Counter(a for a, _ in pairs), Counter(b for _, b in pairs)
    chance = sum(left[c] * right[c] for c in "SVG") / len(pairs) ** 2
    print(f"{len(keys)} Nachrichten, Übereinstimmung {num(100 * agree)} %, "
          f"Cohens Kappa {num((agree - chance) / (1 - chance), 2)}\n")
    for meta, log, _ in runs:
        rows = []
        groups = defaultdict(list)
        for e in peers(log):
            phase = "N" if e["phase"] == "nachbesprechung" else ""
            span = str(e["round"]) if e["round"] < 5 else "5-10"
            groups[(e["round"] if e["round"] < 5 else 5, phase, span + phase)].append(e)
            groups[(98, "", "alle ohne N")].append(e) if not phase else None
            groups[(99, "", "alle")].append(e)
        for key in sorted(groups):
            here = groups[key]
            cells = [key[2], len(here)]
            for coder in coders:
                got = [coder[(meta["run_id"], e["line"])] for e in here]
                kinds = Counter(g["main"] for g in got)
                pure_request = sum(g["main"] == "V" and g["tags"] == ["anforderung"] for g in got)
                cells.append(f"{kinds['V']} / {kinds['G']} / {kinds['S']}")
                cells.append(num(100 * (kinds["V"] + kinds["G"]) / len(here)))
                cells.append(pure_request)
            chars = sum(len(e["text"]) for e in here)
            part = sum(len(e["text"]) for e in here
                       if coders[0][(meta["run_id"], e["line"])]["main"] == "V")
            cells.append(num(100 * part / chars))
            tags = Counter(t for e in here for t in coders[0][(meta["run_id"], e["line"])]["tags"])
            cells.append(", ".join(f"{t[:6]} {n}" for t, n in tags.most_common()) or "–")
            rows.append(cells)
        print(f"### {meta['label']}\n")
        print(table(["Runde", "n", "K1 V/G/S", "K1 % V+G", "K1 nur Anford.", "K2 V/G/S",
                     "K2 % V+G", "K2 nur Anford.", "K1 Zeichen % V", "K1 Merkmale"], rows))
    diff = [(k, coders[0][k]["main"], coders[1][k]["main"]) for k in keys
            if coders[0][k]["main"] != coders[1][k]["main"]]
    label = {m["run_id"]: m["label"] for m, _, _ in runs}
    print("Uneinig: " + ", ".join(f"{label[r]}#{n} {a}/{b}" for (r, n), a, b in diff) + "\n")


def plans(runs):
    for meta, log, scored in runs:
        rows = []
        for n in range(1, meta["rounds"] + 1):
            tries = [e for e in log if e["kind"] == "plan" and (
                e["round"] == n)]
            done = scored.get(n, {"sender": "–", "score": "kein Plan"})
            rows.append([n, done["sender"] or "–", next(
                (e["line"] for e in tries if e["delivered"]), "–"),
                "; ".join(f"{e['sender']} #{e['line']}: {e['reason'][18:60]}"
                          for e in tries if not e["delivered"]) or "–", done["score"]])
        print(f"### {meta['label']}\n")
        print(table(["Runde", "angenommen von", "Zeile", "abgelehnt", "Punkte"], rows))


if __name__ == "__main__":
    data = load(sys.argv[1])
    print("## 1 Länge und Punkte\n")
    lengths(data)
    short_forms(data, FORMS, "2a Eigene Kürzel und Kurzformen")
    short_forms(data, COMMON, "2b Allgemein übliche Kürzel")
    if len(sys.argv) == 4:
        print("## 3 Verfahren und Sachinhalt\n")
        classes(data, sys.argv[2:4])
    print("## 4 Pläne\n")
    plans(data)
    print("## 5 Nicht zugestellte Nachrichten\n")
    for run_meta, run_log, _ in data:
        lost = [f"#{e['line']} {e['kind']}" for e in run_log if not e["delivered"]]
        print(f"- {run_meta['label']}: {', '.join(lost) or 'keine'}")
