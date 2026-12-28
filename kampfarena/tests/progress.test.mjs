// Aufgaben, Schlüssel, Kaufen, Speichern.
import test from 'node:test';
import assert from 'node:assert/strict';
import { SLOTS, START_LOADOUT, TASKS, WEAPONS } from '../src/balance.js';
import { buy, count, equip, freshSave, readSave } from '../src/progress.js';

const wonRound = (s) => { for (let i = 0; i < 5; i++) count(s, 'eliminations'); count(s, 'rounds'); count(s, 'wins'); };

test('Preise und Aufgaben wie abgemacht, vier Waffen je Kategorie', () => {
  const price = { rifle: 0, bow: 5, shotgun: 8, sniper: 15, pistol: 0, flare: 5, smg: 6, revolver: 8, scythe: 0, knife: 5, katana: 9, chainsaw: 10, bomb: 0, smoke: 5, medkit: 8, frost: 10 };
  assert.deepEqual(Object.fromEntries(Object.entries(WEAPONS).map(([id, w]) => [id, w.price])), price);
  for (const slot of SLOTS) assert.equal(Object.values(WEAPONS).filter((w) => w.slot === slot).length, 4);
  assert.deepEqual(TASKS.map((t) => [t.id, t.goal, t.keys]), [['eliminations', 15, 3], ['wins', 2, 2], ['rounds', 5, 1]]);
});

test('Nach drei gewonnenen Runden reicht es für die erste Waffe', () => {
  const s = freshSave(), cheapest = Math.min(...Object.values(WEAPONS).map((w) => w.price).filter(Boolean));
  wonRound(s); wonRound(s);
  assert.ok(s.keys < cheapest);
  wonRound(s);
  assert.ok(s.keys >= cheapest, `${s.keys} Schlüssel`);
});

test('Aufgaben beginnen nach dem Abschluss von vorn, Überschuss bleibt', () => {
  const s = freshSave();
  assert.equal(count(s, 'eliminations', 17), 3);
  assert.equal(s.tasks.eliminations, 2);
  assert.equal(count(s, 'eliminations', 13), 3);
  assert.deepEqual([s.tasks.eliminations, s.keys], [0, 6]);
});

test('Kaufen kostet Schlüssel, legt an und geht nur einmal', () => {
  const s = { ...freshSave(), keys: 9 };
  assert.equal(buy(s, 'chainsaw'), false);
  assert.equal(buy(s, 'katana'), true);
  assert.equal(s.keys, 0);
  assert.equal(s.loadout.melee, 'katana');
  s.keys = 20;
  assert.equal(buy(s, 'katana'), false);
  assert.equal(s.keys, 20);
  equip(s, 'scythe');
  assert.equal(s.loadout.melee, 'scythe');
  equip(s, 'sniper');
  assert.equal(s.loadout.primary, 'rifle', 'nicht gekauft, nicht angelegt');
});

test('Spielstand übersteht das Speichern, kaputte Stände werden repariert', () => {
  const s = { ...freshSave(), keys: 7, difficulty: 'schwer', tutorialDone: true };
  buy(s, 'bow'); count(s, 'wins'); count(s, 'eliminations', 4);
  assert.deepEqual(readSave(JSON.stringify(s)), s);
  for (const bad of [null, '', '{', '[]', '5', 'null']) assert.deepEqual(readSave(bad), freshSave());
  const fixed = readSave(JSON.stringify({ keys: -3, owned: ['bow', 'laser', 5, 'toString'], loadout: { primary: 'sniper', melee: 'bow' }, tasks: { wins: 99 }, difficulty: 'gott' }));
  assert.equal(fixed.keys, 0);
  assert.deepEqual(fixed.loadout, START_LOADOUT);
  assert.ok(fixed.owned.includes('bow') && fixed.owned.length === 5);
  assert.equal(fixed.tasks.wins, 1);
  assert.equal(fixed.difficulty, 'normal');
  // Stand aus Stufe 1
  const old = readSave(JSON.stringify({ difficulty: 'leicht', sound: false, music: true, look: 'schnell', tutorialDone: true, losses: 1 }));
  assert.deepEqual([old.difficulty, old.sound, old.look, old.tutorialDone, old.losses, old.keys], ['leicht', false, 'schnell', true, 1, 0]);
});
