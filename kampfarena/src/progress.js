// Aufgaben, Schlüssel, gekaufte Waffen und Einstellungen. Alles bleibt im Speicher dieses Geräts.
import { DIFFICULTY, SLOTS, START_LOADOUT, TASKS, WEAPONS } from './balance.js';

export const KEY = 'peers-kampfarena';
const STARTERS = Object.values(START_LOADOUT);

export const freshSave = () => ({
  difficulty: 'normal', sound: true, music: true, look: 'mittel', tutorialDone: false, losses: 0,
  keys: 0, owned: [...STARTERS], loadout: { ...START_LOADOUT }, tasks: Object.fromEntries(TASKS.map((t) => [t.id, 0])), seen: [...STARTERS],
});

// Liest einen gespeicherten Stand. Kaputte oder fehlende Teile werden ersetzt, der Rest bleibt erhalten.
export function readSave(text) {
  const out = freshSave();
  let raw = null;
  try { raw = JSON.parse(text ?? 'null'); } catch { /* unlesbar: neu anfangen */ }
  if (!raw || typeof raw !== 'object') return out;
  const count = (v) => (Number.isFinite(v) && v > 0 ? Math.floor(v) : 0);
  const ids = (v) => (Array.isArray(v) ? v.filter((id) => typeof id === 'string' && Object.hasOwn(WEAPONS, id)) : []);
  for (const k of ['sound', 'music', 'tutorialDone']) if (typeof raw[k] === 'boolean') out[k] = raw[k];
  if (typeof raw.difficulty === 'string' && Object.hasOwn(DIFFICULTY, raw.difficulty)) out.difficulty = raw.difficulty;
  if (typeof raw.look === 'string') out.look = raw.look;
  out.losses = count(raw.losses);
  out.keys = count(raw.keys);
  out.owned = [...new Set([...STARTERS, ...ids(raw.owned)])];
  out.seen = [...new Set([...STARTERS, ...ids(raw.seen)])];
  for (const slot of SLOTS) {
    const id = raw.loadout?.[slot];
    if (out.owned.includes(id) && WEAPONS[id].slot === slot) out.loadout[slot] = id;
  }
  for (const t of TASKS) out.tasks[t.id] = count(raw.tasks?.[t.id]) % t.goal;
  return out;
}

// Zählt eine Aufgabe weiter. Liefert die neu verdienten Schlüssel.
export function count(save, id, n = 1) {
  const task = TASKS.find((t) => t.id === id), total = save.tasks[id] + n, done = Math.floor(total / task.goal);
  save.tasks[id] = total % task.goal;
  save.keys += done * task.keys;
  return done * task.keys;
}

export const equip = (save, id) => { if (save.owned.includes(id)) save.loadout[WEAPONS[id].slot] = id; };

// Kauft eine Waffe und legt sie gleich an. false, wenn es nicht geht.
export function buy(save, id) {
  const { price } = WEAPONS[id];
  if (save.owned.includes(id) || save.keys < price) return false;
  save.keys -= price;
  save.owned.push(id);
  equip(save, id);
  return true;
}
