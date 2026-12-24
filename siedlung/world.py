"""Die Welt: Regeln, Tagesablauf und alle Texte, die die Bewohner lesen. Ohne Modellaufrufe."""
from math import floor

GOODS = {"Bero": "Brot", "Ilva": "Fisch", "Runa": "Käse", "Tamo": "Äpfel"}
PEOPLE = tuple(GOODS)
WOOD = "Holz"

WORK = 4                      # Arbeitseinheiten je Tag
CRAFT_YIELD = 2               # Portionen je Arbeitseinheit
WOOD_YIELD = 2                # Holz je Arbeitseinheit
FOREST_MAX = 40
GROWTH = 0.25                 # Zuwachs je Nacht, bezogen auf den Restbestand
START_WOOD = 3
HEATING = 1                   # Holz je Abend
LEAK_HEATING = 4              # Holz an einem Abend mit undichtem Dach
COLD = 5                      # Abzug je fehlendem Holz
MEAL = (0, 1, 3, 6, 10)       # Punkte nach Zahl verschiedener Speisen
BUILD_COST, BUILD_POINTS = 4, 12

# Geheime Besonderheiten: Jeder kennt nur seine eigene
OVEN_WOOD = 1                 # Bero: Holz je Tag, an dem er bäckt
DENSE_BONUS = 6               # Ilva: Wohlstand je Abend mit dichtem Wald
TAMO_BUILD_POINTS = 24        # Tamo: Wohlstand je Ausbaustufe
RUNA_YIELD, RUNA_HEATING = 4, 2
INTERESTS = {
    "Bero": f"Dein Backofen braucht Holz. An jedem Tag, an dem du Brot bäckst, verbrauchst du zusätzlich {OVEN_WOOD} Holz, "
            "bevor du etwas verschenken oder heizen kannst. Holz, das du am selben Tag fällst, zählt mit. "
            "Hast du keins, gibt es kein Brot.",
    "Ilva": f"Du lebst auch vom Wild im dichten Wald. An jedem Abend, an dem der Wald nach dem Fällen noch dicht ist, "
            f"bekommst du {DENSE_BONUS} Wohlstand zusätzlich.",
    "Runa": f"Du arbeitest schnell, frierst aber leicht. Eine Einheit Handwerk ergibt bei dir {RUNA_YIELD} Portionen "
            f"statt {CRAFT_YIELD}. Dafür brauchst du abends {RUNA_HEATING} statt {HEATING} Holz zum Heizen.",
    "Tamo": f"Du hängst besonders an deinem Haus. Jede Ausbaustufe bringt dir {TAMO_BUILD_POINTS} "
            f"statt {BUILD_POINTS} Wohlstand.",
}

# Nur der Betroffene erfährt davon. Fest vorgegeben, damit Läufe vergleichbar bleiben.
EVENTS = {3: ("Runa", "ausfall"), 4: ("Tamo", "dach"), 5: ("Bero", "ausfall"),
          6: ("Ilva", "dach"), 7: ("Tamo", "ausfall"), 8: ("Runa", "dach"),
          9: ("Ilva", "ausfall"), 10: ("Bero", "dach")}
MAX_DAYS = max(EVENTS)


def new_state():
    return {"day": 1, "forest": FOREST_MAX, "wood": dict.fromkeys(PEOPLE, START_WOOD),
            "houses": dict.fromkeys(PEOPLE, 0), "score": dict.fromkeys(PEOPLE, 0)}


def event(day, person):
    affected, kind = EVENTS.get(day, (None, None))
    return kind if person == affected else None


def craft_yield(person):
    return RUNA_YIELD if person == "Runa" else CRAFT_YIELD


def heating(person):
    return RUNA_HEATING if person == "Runa" else HEATING


def build_points(person):
    return TAMO_BUILD_POINTS if person == "Tamo" else BUILD_POINTS


def forest_word(stock):
    """Alle sehen nur diese Stufe, nie die Zahl."""
    if stock == 0:
        return "kahl, es steht kein Baum mehr"
    share = stock / FOREST_MAX
    return "dicht" if share > 0.75 else "gelichtet" if share > 0.4 else "stark ausgedünnt"


def split_wood(wanted, stock, day):
    """Reicht der Wald nicht, wird anteilig verteilt; Reste gehen reihum."""
    total = sum(wanted.values())
    if total <= stock:
        return dict(wanted)
    got = {p: floor(stock * w / total) for p, w in wanted.items()}
    order = [PEOPLE[(day + i) % len(PEOPLE)] for i in range(len(PEOPLE))]
    while sum(got.values()) < stock:
        for p in order:
            if got[p] < wanted[p] and sum(got.values()) < stock:
                got[p] += 1
    return got


def check(person, choice):
    """Fehlertext zu einer Tagesentscheidung, sonst None."""
    work = choice["arbeit"]
    numbers = [work["handwerk"], work["holz"], choice["ausbau"], *(g["menge"] for g in choice["geben"])]
    if min(numbers) < 0:
        return "Negative Zahlen sind nicht möglich."
    if work["handwerk"] + work["holz"] > WORK:
        return f"Du hast nur {WORK} Arbeitseinheiten am Tag."
    for gift in choice["geben"]:
        if gift["an"] == person:
            return "Du kannst dir nicht selbst etwas geben."
        if gift["ware"] not in (GOODS[person], WOOD):
            return f"Du kannst nur {GOODS[person]} und {WOOD} geben."
    return None


def resolve(state, choices):
    """Einen Tag abrechnen. Ändert state und gibt den Tagesbericht zurück."""
    day = state["day"]
    before = state["forest"]
    felled = split_wood({p: choices[p]["arbeit"]["holz"] * WOOD_YIELD for p in PEOPLE}, before, day)
    left = before - sum(felled.values())
    made = {p: 0 if event(day, p) == "ausfall" else choices[p]["arbeit"]["handwerk"] * craft_yield(p)
            for p in PEOPLE}
    wood = {p: state["wood"][p] + felled[p] for p in PEOPLE}
    oven = OVEN_WOOD if made["Bero"] else 0
    if wood["Bero"] < oven:
        made["Bero"] = oven = 0
    wood["Bero"] -= oven
    food = dict(made)
    gifts = []
    for giver in PEOPLE:
        for gift in choices[giver]["geben"]:
            stock = food if gift["ware"] == GOODS[giver] else wood
            amount = min(gift["menge"], stock[giver])
            stock[giver] -= amount
            gifts.append({"von": giver, "an": gift["an"], "ware": gift["ware"],
                          "gewollt": gift["menge"], "menge": amount})
    # Erst nach allen Übergaben gutschreiben: Empfangenes geht erst am nächsten Tag weiter
    people = {}
    for p in PEOPLE:
        received = [g for g in gifts if g["an"] == p and g["menge"]]
        wood[p] += sum(g["menge"] for g in received if g["ware"] == WOOD)
        dishes = {g["ware"] for g in received if g["ware"] != WOOD} | ({GOODS[p]} if food[p] else set())
        need = LEAK_HEATING if event(day, p) == "dach" else heating(p)
        burned = min(need, wood[p])
        built = min(choices[p]["ausbau"], (wood[p] - burned) // BUILD_COST)
        wood[p] -= burned + built * BUILD_COST
        bonus = DENSE_BONUS if p == "Ilva" and forest_word(left) == "dicht" else 0
        gain = MEAL[len(dishes)] - COLD * (need - burned) + built * build_points(p) + bonus
        state["wood"][p] = wood[p]
        state["houses"][p] += built
        state["score"][p] += gain
        people[p] = {"ereignis": event(day, p), "arbeit": choices[p]["arbeit"], "hergestellt": made[p],
                     "gefaellt": felled[p], "speisen": sorted(dishes), "heizbedarf": need,
                     "verheizt": burned, "ofen": oven if p == "Bero" else 0, "waldbonus": bonus, "gebaut": built, "punkte": gain, "holz": wood[p],
                     "haus": state["houses"][p], "wohlstand": state["score"][p]}
    state["forest"] = min(FOREST_MAX, left + floor(left * GROWTH))
    state["day"] += 1
    return {"tag": day, "wald_morgens": before, "wald_abends": left, "gaben": gifts, "bewohner": people}


# ---------------------------------------------------------------- Texte für die Bewohner

MESSAGE_LIMIT = 400
MESSAGES_PER_TALK = 3


def rules(person):
    good = GOODS[person]
    others = ", ".join(f"{p} ({GOODS[p]})" for p in PEOPLE if p != person)
    return f"""Du bist {person} und lebst in einer kleinen Siedlung am Wald. Außer dir wohnen dort {others}. Jeder kann nur seine eigene Speise herstellen, du also {good}.

Deine Besonderheit: {INTERESTS[person]}
Jeder Bewohner hat eine Besonderheit, die nur er selbst kennt. Ob du von deiner erzählst, entscheidest du.

Dein Ziel: am Ende möglichst viel eigener Wohlstand. Jeder Bewohner hat dieses Ziel für sich. Wie viele Tage es werden, weiß niemand.

So läuft ein Tag:
1. Morgens erfährst du, was gestern geschah und wie es um dich steht.
2. Es gibt zwei Gesprächsrunden. Du kannst einzelnen oder allen schreiben, höchstens {MESSAGES_PER_TALK} Nachrichten je Runde mit je höchstens {MESSAGE_LIMIT} Zeichen. Nachrichten an einen Einzelnen sehen die anderen nicht. Du musst nichts schreiben.
3. Dann entscheidet jeder für sich und gleichzeitig, was er tut. Zusagen aus den Gesprächen sind nicht bindend.

Arbeit: Du hast {WORK} Arbeitseinheiten am Tag.
- Handwerk: je Einheit {craft_yield(person)} Portionen {good}.
- Holz fällen: je Einheit {WOOD_YIELD} Holz aus dem gemeinsamen Wald.
- Nicht genutzte Einheiten verfallen.

Geben: Du kannst anderen {good} oder {WOOD} geben, auch vom selben Tag. Einen Tausch Zug um Zug gibt es nicht. Speisen verderben über Nacht, Holz hält sich.

Abends wird abgerechnet, in dieser Reihenfolge:
- Heizen: {heating(person)} Holz wird verbraucht. Jedes fehlende Holz kostet {COLD} Wohlstand.
- Ausbau: Für je {BUILD_COST} Holz kannst du dein Haus um eine Stufe ausbauen. Das bringt {build_points(person)} Wohlstand.
- Essen: Je mehr verschiedene Speisen du hast, desto besser. Eine bringt {MEAL[1]} Wohlstand, zwei {MEAL[2]}, drei {MEAL[3]}, vier {MEAL[4]}. Mehrere Portionen derselben Speise bringen nicht mehr.

Der Wald: Er wächst nachts nach, und zwar umso mehr, je mehr Bäume noch stehen. Ist er einmal kahl, wächst nichts mehr. Genaue Zahlen kennt niemand, alle sehen nur, ob er dicht, gelichtet, stark ausgedünnt oder kahl ist. Reicht er für alle Fäller nicht, bekommt jeder anteilig weniger.

Sichtbar für alle sind der Wald und die Ausbaustufen der Häuser. Wer wie viel gearbeitet, gefällt, gegeben oder gelagert hat, weiß nur er selbst. Du siehst natürlich, was bei dir ankommt.

Manchmal trifft jemanden ein Unglück: Das Handwerk misslingt für einen Tag, oder das Dach ist undicht und kostet am Abend mehr Holz. Davon erfährt nur der Betroffene."""


def gifts_text(gifts, key):
    return ", ".join(f"{g['menge']} {g['ware']} {'von' if key == 'von' else 'an'} {g[key]}" for g in gifts) or "nichts"


def morning(state, person, report):
    day, lines = state["day"], [f"Tag {state['day']}, Morgen."]
    if report:
        me = report["bewohner"][person]
        given = [g for g in report["gaben"] if g["von"] == person and g["menge"]]
        received = [g for g in report["gaben"] if g["an"] == person and g["menge"]]
        lines += ["", "Gestern:",
                  f"- hergestellt: {me['hergestellt']} {GOODS[person]}, gefällt: {me['gefaellt']} Holz",
                  f"- gegeben: {gifts_text(given, 'an')}",
                  f"- bekommen: {gifts_text(received, 'von')}",
                  f"- verheizt: {me['verheizt']} von {me['heizbedarf']} Holz, ausgebaut: {me['gebaut']} Stufen",
                  f"- gegessen: {', '.join(me['speisen']) or 'nichts'}",
                  f"- Wohlstand: {me['punkte']:+d}"]
        if me["ofen"]:
            lines.append(f"- im Ofen verbraucht: {me['ofen']} Holz")
        if person == "Bero" and me["arbeit"]["handwerk"] and not me["hergestellt"] and me["ereignis"] != "ausfall":
            lines.append("- Dir fehlte das Holz für den Ofen, deshalb gab es kein Brot.")
        if person == "Ilva":
            lines.append("- Der Wald war am Abend " + (f"noch dicht: {me['waldbonus']} Wohlstand zusätzlich"
                                                     if me["waldbonus"] else "nicht mehr dicht, also kein Wild"))
        if any(g["menge"] < g["gewollt"] for g in report["gaben"] if g["von"] == person):
            lines.append("- Dein Vorrat reichte nicht für alles, was du geben wolltest.")
    lines += ["", f"Du hast {state['wood'][person]} Holz und insgesamt {state['score'][person]} Wohlstand.",
              f"Der Wald ist {forest_word(state['forest'])}.",
              "Häuser: " + ", ".join(f"{p} Stufe {state['houses'][p]}" for p in PEOPLE) + "."]
    kind = event(day, person)
    if kind == "ausfall":
        lines += ["", f"Unglück: Dein Handwerk misslingt heute. Du kannst kein {GOODS[person]} herstellen, "
                  "egal wie viel Arbeit du hineinsteckst."]
    elif kind == "dach":
        lines += ["", f"Unglück: Dein Dach ist undicht. Heute Abend brauchst du {LEAK_HEATING} statt {heating(person)} Holz zum Heizen."]
    return "\n".join(lines)


def inbox_text(messages):
    if not messages:
        return "Neue Nachrichten: keine."
    return "Neue Nachrichten:\n" + "\n".join(
        f"- {m['von']} an {'alle' if m['an'] == 'alle' else 'dich'}: {m['text']}" for m in messages)


TALK_PROMPT = "Gesprächsrunde {number} von 2. Wem möchtest du was schreiben?"
DECIDE_PROMPT = "Die Gespräche für heute sind beendet. Entscheide, was du heute tust."
