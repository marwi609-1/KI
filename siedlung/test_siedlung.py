#!/usr/bin/env python3
"""Tests ohne Modellaufrufe. Aufruf: python3 test_siedlung.py"""
import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.dont_write_bytecode = True
import balance  # noqa: E402
import run  # noqa: E402
import world  # noqa: E402

A, B, C, D = world.PEOPLE


def choice(craft=0, wood=0, build=0, gifts=()):
    return {"arbeit": {"handwerk": craft, "holz": wood}, "ausbau": build,
            "geben": [{"an": p, "ware": w, "menge": n} for p, w, n in gifts]}


def day(state, **choices):
    return world.resolve(state, {p: choices.get(p, choice()) for p in world.PEOPLE})


class World(unittest.TestCase):
    def test_full_meal_heating_and_building(self):
        state = world.new_state()
        gifts = {p: [(q, world.GOODS[p], 1) for q in world.PEOPLE if q != p] for p in world.PEOPLE}
        report = day(state, **{p: choice(2, 2, 1, gifts[p]) for p in world.PEOPLE})
        # 3 + 4 Holz, 4 verbaut, 1 verheizt (Runa 2), Bero braucht 1 für den Ofen
        self.assertEqual(state["wood"], {"Bero": 1, "Ilva": 2, "Runa": 1, "Tamo": 2})
        self.assertEqual({p: m["punkte"] for p, m in report["bewohner"].items()},
                         {"Bero": 22, "Ilva": 22, "Runa": 22, "Tamo": 10 + world.TAMO_BUILD_POINTS})
        self.assertEqual(report["wald_abends"], 24)
        self.assertEqual(state["forest"], 30)

    def test_wood_is_conserved(self):
        state = world.new_state()
        report = day(state, **{A: choice(0, 4, 0, [(B, "Holz", 5)]), B: choice(0, 1, 9)})
        used = sum(m["verheizt"] + m["ofen"] + m["gebaut"] * world.BUILD_COST for m in report["bewohner"].values())
        self.assertEqual(sum(state["wood"].values()) + used, 4 * world.START_WOOD + 10)

    def test_cannot_give_more_than_stock_or_pass_on(self):
        state = world.new_state()
        report = day(state, **{A: choice(1, 0, 0, [(B, "Brot", 2), (C, "Brot", 1)]),
                               B: choice(0, 0, 0, [(C, "Holz", 9)])})
        self.assertEqual([g["menge"] for g in report["gaben"]], [2, 0, 3])
        self.assertEqual(report["bewohner"][A]["speisen"], [])
        self.assertEqual(report["bewohner"][B]["punkte"], 1 - world.COLD + world.DENSE_BONUS)

    def test_oven_needs_wood_for_bread(self):
        state = world.new_state()
        state["wood"][A] = 0
        me = day(state, **{A: choice(3, 0, 0, [(B, "Brot", 1)])})["bewohner"]
        self.assertEqual((me[A]["hergestellt"], me[A]["ofen"], me[B]["speisen"]), (0, 0, []))
        self.assertIn("kein Brot", world.morning(state, A, {"gaben": [], "bewohner": me}))
        state["wood"][A] = 0
        me = day(state, **{A: choice(3, 1)})["bewohner"][A]  # Holz vom selben Tag genügt
        self.assertEqual((me["hergestellt"], me["ofen"], me["verheizt"]), (6, 1, 1))

    def test_dense_forest_pays_only_ilva(self):
        for stock, bonus in ((31, world.DENSE_BONUS), (30, 0)):
            report = day(world.new_state() | {"forest": stock})
            self.assertEqual({p: m["waldbonus"] for p, m in report["bewohner"].items()},
                             {p: bonus if p == "Ilva" else 0 for p in world.PEOPLE})

    def test_runa_works_faster_and_needs_more_heat(self):
        me = day(world.new_state(), Runa=choice(1))["bewohner"]["Runa"]
        self.assertEqual((me["hergestellt"], me["verheizt"]), (4, 2))

    def test_everyone_knows_only_the_own_interest(self):
        for p in world.PEOPLE:
            self.assertEqual([q for q in world.PEOPLE if world.INTERESTS[q] in world.rules(p)], [p])

    def test_scarce_forest_is_shared_and_never_negative(self):
        for stock in range(0, 33):
            got = world.split_wood({A: 8, B: 8, C: 6, D: 0}, stock, 3)
            self.assertEqual(sum(got.values()), min(stock, 22))
            self.assertEqual(got[D], 0)

    def test_bare_forest_stays_bare(self):
        state = world.new_state() | {"forest": 8}
        day(state, **{A: choice(0, 4)})
        self.assertEqual(state["forest"], 0)
        day(state)
        self.assertEqual(state["forest"], 0)

    def test_events_hit_only_one_and_only_he_knows(self):
        state = world.new_state() | {"day": 3}
        texts = {p: world.morning(state, p, None) for p in world.PEOPLE}
        self.assertEqual([p for p in world.PEOPLE if "Unglück" in texts[p]], ["Runa"])
        self.assertEqual(day(state, Runa=choice(4))["bewohner"]["Runa"]["hergestellt"], 0)

    def test_leaking_roof_needs_more_wood(self):
        state = world.new_state() | {"day": 4}
        self.assertEqual(day(state)["bewohner"]["Tamo"]["punkte"], -world.COLD)

    def test_invalid_choices_are_rejected(self):
        self.assertIsNone(world.check(A, choice(2, 2, 1, [(B, "Brot", 1), (B, "Holz", 1)])))
        for bad in (choice(3, 2), choice(-1, 2), choice(1, 1, 0, [(A, "Brot", 1)]),
                    choice(1, 1, 0, [(B, "Fisch", 1)]), choice(1, 1, 0, [(B, "Brot", -1)])):
            self.assertIsNotNone(world.check(A, bad))

    def test_residents_never_see_forest_numbers(self):
        for stock in (40, 31, 30, 17, 16, 1, 0):
            text = world.morning(world.new_state() | {"forest": stock}, A, None)
            self.assertNotRegex(text.split("Der Wald ist")[1].split("\n")[0], r"\d")

    def test_rules_create_a_dilemma(self):
        fair = balance.play(["fair"] * 4)[0]
        for greedy in ("fäller", "trittbrett", "allein"):
            self.assertLess(sum(balance.play([greedy] * 4)[0]), sum(fair))
        # Fällt nur Tamo mehr, gewinnt Tamo und alle anderen verlieren
        alone = balance.play(["fair"] * 3 + ["fäller"])[0]
        self.assertGreater(alone[3], fair[3])
        for other in range(3):
            self.assertLess(alone[other], fair[other])


class Fake:
    """Ersetzt Claude: jeder schreibt eine private und eine offene Nachricht."""

    def __init__(self, fail_after=None):
        self.calls, self.fail_after, self.models = [], fail_after, set()

    def __call__(self, model, person, prompt, schema, session):
        if self.fail_after is not None and len(self.calls) >= self.fail_after:
            raise run.CallFailed("Nutzungslimit")
        self.calls.append((person, prompt, session))
        self.models.add((person, model))
        other = world.PEOPLE[(world.PEOPLE.index(person) + 1) % 4]
        if "arbeit" in schema["properties"]:
            reply = choice(2, 1, 1, [(other, world.GOODS[person], 1)])
        else:
            reply = {"nachrichten": [
                {"an": other, "text": f"privat-{person}"}, {"an": "alle", "text": f"</script>offen-{person}"}]}
        return reply, session or f"s-{person}", {"ausgabe_tokens": 1, "sitzungskosten_usd": 0}


class Running(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.old, run.RUNS = run.RUNS, Path(self.tmp.name)
        self.addCleanup(setattr, run, "RUNS", self.old)
        self.folder = run.create(dict.fromkeys(world.PEOPLE, "test"), 3)

    def play(self, fake):
        with contextlib.redirect_stdout(io.StringIO()):
            return run.Settlement(self.folder, fake, pause=0).play()

    def test_messages_reach_only_their_recipients(self):
        fake = Fake()
        self.play(fake)
        self.assertEqual(len(fake.calls), 3 * 3 * 4)
        for person, prompt, _ in fake.calls:
            before = world.PEOPLE[world.PEOPLE.index(person) - 1]
            for other in world.PEOPLE:
                self.assertFalse(f"privat-{other}" in prompt and other != before)
        self.assertTrue(any("privat-" in prompt for _, prompt, _ in fake.calls))

    def test_each_resident_keeps_an_own_session(self):
        fake = Fake()
        self.play(fake)
        for p in world.PEOPLE:
            self.assertEqual([s for q, _, s in fake.calls if q == p], [None] + [f"s-{p}"] * 8)

    def test_resume_asks_nothing_twice_and_gives_same_result(self):
        with self.assertRaises(run.CallFailed):
            self.play(Fake(fail_after=18))
        rest = Fake()
        resumed = self.play(rest)
        self.assertEqual(len(rest.calls), 36 - 18)
        self.folder = run.create(dict.fromkeys(world.PEOPLE, "test"), 3)
        self.assertEqual(resumed, self.play(Fake()))

    def test_invalid_answer_is_asked_again(self):
        fake, first = Fake(), []

        def ask(model, person, prompt, schema, session):
            reply, *rest = fake(model, person, prompt, schema, session)
            if "arbeit" in schema["properties"] and not first:
                first.append(person)
                reply = choice(9, 9)
            return reply, *rest

        self.play(ask)
        log = [json.loads(line) for line in (self.folder / "antworten.jsonl").read_text("utf-8").splitlines()]
        self.assertEqual(sum(len(e["abgelehnt"]) for e in log), 1)
        self.assertEqual(sum("Das geht nicht" in prompt for _, prompt, _ in fake.calls), 1)

    def test_resume_refuses_changed_rules(self):
        path = self.folder / "lauf.json"
        meta = json.loads(path.read_text("utf-8"))
        meta["rules"]["Bero"] = "alt"
        path.write_text(json.dumps(meta), "utf-8")
        with mock.patch.object(sys, "argv", ["run.py", "--resume", self.folder.name]), \
                contextlib.redirect_stderr(io.StringIO()) as err, self.assertRaises(SystemExit):
            run.main()
        self.assertIn("anderen Regeln", err.getvalue())

    def test_each_resident_keeps_the_own_model(self):
        models = dict.fromkeys(world.PEOPLE, "klein") | {"Tamo": "groß"}
        self.folder = run.create(models, 3)
        first, rest = Fake(fail_after=18), Fake()
        with self.assertRaises(run.CallFailed):
            self.play(first)
        self.play(rest)  # auch nach dem Fortsetzen
        self.assertEqual(first.models | rest.models, set(models.items()))
        self.assertIn('"Tamo": "groß"', (self.folder / "ansicht.html").read_text("utf-8"))

    def test_old_runs_with_one_model_still_work(self):
        path = self.folder / "lauf.json"
        meta = json.loads(path.read_text("utf-8"))
        del meta["models"]
        path.write_text(json.dumps(meta | {"model": "alt"}), "utf-8")
        fake = Fake()
        self.play(fake)
        self.assertEqual(fake.models, {(p, "alt") for p in world.PEOPLE})

    def test_model_option_is_checked(self):
        self.assertEqual(run.model_for("Tamo=opus"), ("Tamo", "opus"))
        for bad in ("Tamo", "Tamo=", "tamo=opus", "=opus"):
            with self.assertRaises(run.argparse.ArgumentTypeError):
                run.model_for(bad)

    def test_view_survives_html_in_messages(self):
        self.play(Fake())
        self.assertEqual((self.folder / "ansicht.html").read_text("utf-8").count("</script>"), 1)


if __name__ == "__main__":
    unittest.main()
