// Balance-Messung mit dem Testspieler, verteilt auf mehrere Kerne.
//   node tools/balance.mjs [Runden je Messpunkt, Vorgabe 40]
//   node tools/balance.mjs waffen [n]   jede Waffe einzeln in der Startausrüstung getauscht
//   node tools/balance.mjs kombis       alle 256 Ausrüstungen durch alle fünf Kämpfe
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';
import { availableParallelism } from 'node:os';
import { FORMS, SLOTS, START_LOADOUT, WEAPONS } from '../src/balance.js';
import { Round, STEP } from '../src/sim.js';
import { Bot, SKILLS } from './bot.mjs';

// Ganze Runden: Siegquote und Dauer.
export function playRounds({ skill, difficulty, n, only, ban, camp, scope, loadout, seed = 1 }) {
  let wins = 0, time = 0, playerPoints = 0;
  for (let i = 0; i < n; i++) {
    const round = new Round({ difficulty, seed: seed + i * 7919, loadout });
    const bot = new Bot(SKILLS[skill], seed + i * 104729, { only, ban, camp, scope });
    let steps = 0;
    while (round.phase !== 'over' && steps < 60 * 600) { round.step(bot.input(round)); steps++; round.events.length = 0; }
    wins += round.score.player >= 5;
    playerPoints += round.score.player;
    time += steps * STEP;
  }
  return { win: wins / n, time: time / n, points: playerPoints / n };
}

// Einzelne Kämpfe: Wie oft und wie schnell schlägt er KOBOLT in Fassung `form`?
export function playFights({ skill, difficulty, n, form, only, ban, camp, scope, loadout, seed = 1 }) {
  let wins = 0, time = 0;
  for (let i = 0; i < n; i++) {
    const round = new Round({ difficulty, seed: seed + i * 7919, startForm: form, loadout });
    const bot = new Bot(SKILLS[skill], seed + i * 104729, { only, ban, camp, scope });
    let steps = 0;
    while (round.phase !== 'ko' && steps < 60 * 90) { round.step(bot.input(round)); steps++; round.events.length = 0; }
    wins += round.score.player >= form;
    time += round.stats.fightTime;
  }
  return { win: wins / n, time: time / n };
}

// Schafft diese Ausrüstung jeden der fünf Kämpfe? Zählt die Versuche bis zum ersten Sieg (0 = nie).
export function tryLoadout({ skill, difficulty, loadout, max = 12 }) {
  return FORMS.map((_, k) => {
    for (let i = 0; i < max; i++) if (playFights({ skill, difficulty, n: 1, form: k + 1, loadout, seed: 11 + i * 977 }).win) return i + 1;
    return 0;
  });
}

export function allLoadouts() {
  const ids = SLOTS.map((slot) => Object.keys(WEAPONS).filter((id) => WEAPONS[id].slot === slot));
  return ids.reduce((list, group) => list.flatMap((l) => group.map((id) => ({ ...l, [WEAPONS[id].slot]: id }))), [{}]);
}

if (!isMainThread && workerData?.balance) {
  parentPort.on('message', (job) => parentPort.postMessage({ id: job.id, result: (job.combo ? tryLoadout : job.form ? playFights : playRounds)(job) }));
}

export async function runJobs(jobs) {
  const size = Math.min(jobs.length, Math.max(1, availableParallelism() - 4));
  const results = new Array(jobs.length);
  let next = 0;
  await Promise.all(Array.from({ length: size }, () => new Promise((resolve, reject) => {
    const w = new Worker(new URL(import.meta.url), { workerData: { balance: true } });
    const feed = () => {
      if (next < jobs.length) w.postMessage({ ...jobs[next], id: next++ });
      else w.terminate().then(resolve);
    };
    w.on('message', ({ id, result }) => { results[id] = result; feed(); });
    w.on('error', reject);
    feed();
  })));
  return results;
}

const isScript = isMainThread && process.argv[1] && import.meta.url.endsWith(process.argv[1].split('/').pop());
if (isScript && process.argv[2] === 'kombis') {
  const list = allLoadouts(), res = await runJobs(list.map((loadout) => ({ combo: true, skill: 'geuebt', difficulty: 'normal', loadout })));
  const bad = list.filter((_, i) => res[i].includes(0));
  console.log(`${list.length} Ausrüstungen, ${bad.length} ohne Sieg in mindestens einem Kampf`);
  list.forEach((l, i) => { if (res[i].some((v) => v === 0 || v > 5)) console.log(Object.values(l).join(' + ').padEnd(44), res[i].join(' ')); });
} else if (isScript && process.argv[2] === 'waffen') {
  const n = Number(process.argv[3] ?? 40), ids = Object.keys(WEAPONS), pct = (v) => `${Math.round(v * 100)}%`.padStart(5);
  const alone = ids.filter((id) => WEAPONS[id].slot !== 'gadget');
  const jobs = [
    ...ids.flatMap((id) => [1, 2, 3, 4, 5].map((form) => ({ skill: 'mittel', difficulty: 'schwer', n, form, loadout: { ...START_LOADOUT, [WEAPONS[id].slot]: id } }))),
    ...alone.flatMap((id) => [1, 2, 3, 4, 5].map((form) => ({ skill: 'geuebt', difficulty: 'normal', n, form, only: WEAPONS[id].slot, loadout: { ...START_LOADOUT, [WEAPONS[id].slot]: id } }))),
  ];
  const res = await runJobs(jobs);
  const table = (list, from) => list.forEach((id, i) => { const f = res.slice(from + i * 5, from + i * 5 + 5); console.log(WEAPONS[id].name.padEnd(22), f.map((x) => `${pct(x.win)} ${x.time.toFixed(0).padStart(2)}s`).join('  '), '  Mittel', pct(f.reduce((a, x) => a + x.win, 0) / 5)); });
  console.log('Eine Waffe getauscht, Rest Startausrüstung (mittel, Schwer), Kampf 1 bis 5');
  table(ids, 0);
  console.log('\nNur diese eine Waffe (geübt, Normal)');
  table(alone, ids.length * 5);
} else if (isScript) {
  const n = Number(process.argv[2] ?? 40);
  const pct = (v) => `${Math.round(v * 100)}%`.padStart(5);
  const started = Date.now();
  const policies = { passend: {}, 'nur Gewehr': { only: 'primary' }, 'nur Pistole': { only: 'secondary' }, 'nur Sense': { only: 'melee' }, 'nur Bombe': { only: 'gadget' }, 'ohne Bombe': { ban: 'gadget' }, 'immer oben': { camp: true } };
  const difficulties = ['leicht', 'normal', 'schwer'];
  const jobs = [];
  for (const skill of Object.keys(SKILLS)) for (const difficulty of difficulties) jobs.push({ skill, difficulty, n });
  for (const opts of Object.values(policies)) {
    jobs.push({ skill: 'mittel', difficulty: 'normal', n, ...opts });
    for (let form = 1; form <= 5; form++) jobs.push({ skill: 'mittel', difficulty: 'normal', n: n * 2, form, ...opts });
  }
  const res = await runJobs(jobs);
  let i = 0;
  console.log('Runden: Siegquote (Dauer mit Countdown und Pausen)');
  console.log('            ' + difficulties.map((d) => d.padEnd(14)).join(''));
  for (const skill of Object.keys(SKILLS)) {
    console.log(skill.padEnd(9), difficulties.map(() => { const r = res[i++]; return `${pct(r.win)} (${Math.round(r.time)}s)`.padEnd(14); }).join(''));
  }
  console.log('\nTestspieler „mittel“ auf Normal: ganze Runde | je Kampf Siegquote und Dauer');
  for (const name of Object.keys(policies)) {
    const total = res[i++];
    const fights = [1, 2, 3, 4, 5].map(() => { const r = res[i++]; return `${pct(r.win)} ${r.time.toFixed(0).padStart(2)}s`; });
    console.log(name.padEnd(12), `${pct(total.win)} |`, fights.join('  '));
  }
  console.log(`\n${((Date.now() - started) / 1000).toFixed(1)} s`);
}
