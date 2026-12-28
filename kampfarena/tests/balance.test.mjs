// Prüft die Balance-Ziele mit dem Testspieler. Großzügige Grenzen, damit Zufall nicht stört.
import test from 'node:test';
import assert from 'node:assert/strict';
import { runJobs } from '../tools/balance.mjs';

const n = 36;
const mid = { skill: 'mittel', difficulty: 'normal' };
const solo = ['primary', 'secondary', 'melee', 'gadget'];
const forms = [1, 2, 3, 4, 5];

test('Balance der Startwaffen', async (t) => {
  const jobs = [
    { skill: 'neuling', difficulty: 'leicht', n }, { skill: 'geuebt', difficulty: 'schwer', n }, { skill: 'neuling', difficulty: 'schwer', n }, { ...mid, n },
    ...forms.map((form) => ({ ...mid, n: n * 2, form })),
    ...forms.map((form) => ({ ...mid, n: n * 2, form, ban: 'gadget' })),
    ...forms.map((form) => ({ ...mid, n: n * 2, form, camp: true })),
    ...solo.flatMap((only) => forms.map((form) => ({ ...mid, n: n * 2, form, only }))),
  ];
  const r = await runJobs(jobs);
  const mixed = r.slice(4, 9), noBomb = r.slice(9, 14), alone = solo.map((_, i) => r.slice(19 + i * 5, 24 + i * 5));

  await t.test('Neulinge gewinnen auf Leicht meistens', () => assert.ok(r[0].win >= 0.6, `${r[0].win}`));
  await t.test('Geübte haben auf Schwer eine faire Chance, Neulinge kaum', () => { assert.ok(r[1].win >= 0.4, `${r[1].win}`); assert.ok(r[2].win <= 0.35, `${r[2].win}`); });
  await t.test('Kampf 3 und 5 sind ohne Bombe zu schaffen', () => { assert.ok(noBomb[2].win >= 0.25, `${noBomb[2].win}`); assert.ok(noBomb[4].win >= 0.15, `${noBomb[4].win}`); });
  await t.test('Oben stehen bleiben ist kein sicherer Platz und nicht der beste Weg', () => {
    const camp = r.slice(14, 19), all = (list) => list.reduce((p, x) => p * x.win, 1);
    assert.ok(all(camp) < all(mixed), `oben ${all(camp).toFixed(2)} gegen gemischt ${all(mixed).toFixed(2)}`);
    assert.ok(camp.every((x) => x.win < 0.97), camp.map((x) => x.win.toFixed(2)).join(' '));
  });
  await t.test('Keine Startwaffe allein ist der beste Weg durch alle fünf Kämpfe', () => {
    const all = (list) => list.reduce((p, x) => p * x.win, 1);
    alone.forEach((list, i) => assert.ok(all(list) < all(mixed), `${solo[i]}: ${all(list).toFixed(2)} gegen gemischt ${all(mixed).toFixed(2)}`));
  });
});
