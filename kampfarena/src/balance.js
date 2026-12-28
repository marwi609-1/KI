// Alle Spielwerte an einer Stelle. Längen in Welteinheiten (50 = 1 Meter, Arena 1500 x 1000), Zeiten in
// Sekunden, Winkel in Rad. Nach Änderungen `npm run balance` laufen lassen.

export const ARENA = { w: 1500, h: 1000 };

export const ROUND = {
  pointsToWin: 5,
  countdown: 2.4, // 3 Schläge zu je 0,8 s
  reveal: 1.6, // so lange zeigt die Kamera eine neue Fassung, bevor gezählt wird
  koPause: 2.1, // Zeit für Explosion und Schriftzug
  photoFinish: 0.25, // fällt der Roboter so kurz nach dem Spieler, gilt das als gleichzeitig
};

export const PLAYER = {
  hp: 100,
  radius: 24,
  speed: 235,
  accel: 14, // höher = direkter
  aimAssist: 0.045, // so weit (Rad) neben dem Roboter zählt ein Schuss noch als Treffer
  aimPull: 0.55, // beim Feuern zieht der Blick so schnell (Rad/s) zum Roboter, nur bei Touch
  eye: 82, // Augenhöhe
  height: 92,
  jump: 235, // Absprung-Tempo, ergibt knapp 1 m Höhe
  gravity: 620,
  view: 58, // Bildwinkel in Grad (senkrecht)
  fireThreshold: 0.35, // ab diesem Ausschlag des Ziel-Sticks wird angegriffen
};

// Zielfernrohr (Knopf, für jede Waffe mit `scope` = Bildwinkel in Grad, kleiner = stärkerer Zoom).
export const SCOPE = {
  moveFactor: 0.5, // so langsam läuft man damit höchstens
  spread: 0.6, // Streuung und Zielhilfe schrumpfen auf diesen Anteil (Schrot streut wie immer)
};

// Eine Waffe je Kategorie. `kind` legt die Spielweise fest (Code in sim.js), der Rest sind Werte.
//   gun: Dauerfeuer   draw: halten spannt, loslassen schießt   melee: Hieb   throw: halten zielt, loslassen wirft
//   heal: heilt sich   beam: Strahl, solange die Ladung reicht
// price: Schlüssel im Shop, 0 = Startwaffe. loud: Schüsse verraten die Position. moveFactor: Tempo beim Angreifen,
// carry: Tempo beim Tragen. how: Bedienung beim ersten Mal. info: Text im Shop.
export const WEAPONS = {
  // Primär
  rifle: {
    name: 'Gewehr', slot: 'primary', kind: 'gun', scope: 26, price: 0, loud: true,
    damage: 7, rate: 7.5, mag: 26, reload: 1.7, speed: 860, range: 900, spread: 0.045,
    moveFactor: 0.68, bulletRadius: 5, knock: 14,
    info: 'Dauerfeuer auf mittlere und weite Entfernung. Macht dich beim Schießen langsamer.',
  },
  bow: {
    name: 'Bogen', slot: 'primary', kind: 'draw', scope: 28, price: 5, loud: false,
    damage: [10, 48], draw: 0.85, minDraw: 0.18, rate: 3, speed: 1250, range: 950, spread: 0.004,
    moveFactor: 0.82, bulletRadius: 6, knock: 60,
    how: 'Halten spannt den Bogen, loslassen schießt',
    info: 'Je länger du spannst, desto mehr Schaden. Völlig lautlos: KOBOLT hört nicht, woher der Pfeil kam.',
  },
  shotgun: {
    name: 'Schrotflinte', slot: 'primary', kind: 'gun', scope: 38, price: 8, loud: true,
    damage: 6.3, pellets: 8, falloff: [150, 430, 0.25], rate: 1.15, mag: 5, reload: 1.9, speed: 950, range: 480, spread: 0.075,
    moveFactor: 0.85, bulletRadius: 4, knock: 26,
    how: 'Geh nah ran, dann erst schießen',
    info: 'Aus der Nähe heftig, aus der Ferne fast nur Lärm.',
  },
  sniper: {
    name: 'Scharfschützengewehr', slot: 'primary', kind: 'draw', scope: 15, price: 15, loud: true, zoom: 32, laser: true,
    damage: [24, 74], draw: 0.68, minDraw: 0.25, rate: 0.9, mag: 3, reload: 2.2, speed: 2800, range: 1800, spread: 0,
    moveFactor: 0.38, bulletRadius: 6, knock: 120,
    how: 'Halten zoomt und zeigt die Ziellinie, loslassen schießt',
    info: 'Riesiger Schaden, trifft sofort. Dafür wenig Schuss, und beim Zielen kommst du kaum vom Fleck.',
  },
  // Sekundär
  pistol: {
    name: 'Pistole', slot: 'secondary', kind: 'gun', scope: 32, price: 0, loud: true,
    damage: 12.5, rate: 2.6, mag: 9, reload: 1.1, speed: 1450, range: 1000, spread: 0.006,
    moveFactor: 1, bulletRadius: 6, knock: 30,
    info: 'Genau, und du bleibst beim Schießen voll in Bewegung.',
  },
  flare: {
    name: 'Leuchtpistole', slot: 'secondary', kind: 'gun', scope: 34, price: 5, loud: true,
    damage: 14, burn: { time: 3.6, dps: 11 }, rate: 2, mag: 1, reload: 1.7, speed: 760, range: 850, spread: 0.008,
    moveFactor: 1, bulletRadius: 9, knock: 30,
    how: 'Ein Schuss, dann brennt er. Zeit für Deckung!',
    info: 'Setzt KOBOLT in Brand. Solange er brennt, weicht er nicht aus.',
  },
  smg: {
    name: 'Maschinenpistole', slot: 'secondary', kind: 'gun', scope: 36, price: 6, loud: true,
    damage: 4.3, rate: 14, mag: 32, reload: 1.5, speed: 900, range: 600, spread: 0.085,
    moveFactor: 0.92, bulletRadius: 5, knock: 7,
    info: 'Spuckt Kugeln ohne Ende, trifft damit aber nur auf kurze Entfernung gut.',
  },
  revolver: {
    name: 'Revolver', slot: 'secondary', kind: 'gun', scope: 28, price: 8, loud: true,
    damage: 29, rate: 1.45, mag: 5, reload: 2, speed: 1500, range: 1000, spread: 0.008,
    moveFactor: 0.9, bulletRadius: 6, knock: 110,
    info: 'Fünf Schuss, jeder tut weh und schubst ihn zurück. Danebenschießen ist teuer.',
  },
  // Nahkampf
  scythe: {
    name: 'Sense', slot: 'melee', kind: 'melee', price: 0, loud: false,
    damage: 24, rate: 1.35, range: 108, arc: Math.PI, moveFactor: 1, windup: 0.09, knock: 150,
    info: 'Weiter Schwung im Halbkreis. Trifft auch, wenn du nicht genau zielst.',
  },
  knife: {
    name: 'Messer', slot: 'melee', kind: 'melee', price: 5, loud: false,
    damage: 11, backBonus: 2.8, rate: 3.6, range: 78, arc: 1.5, moveFactor: 1.12, carry: 1.12, windup: 0.04, knock: 10,
    how: 'Von hinten macht das Messer fast dreimal so viel Schaden',
    info: 'Schnell, und du läufst damit schneller. In den Rücken macht es fast dreifachen Schaden.',
  },
  katana: {
    name: 'Katana', slot: 'melee', kind: 'melee', price: 9, loud: false,
    damage: 26, rate: 1.7, range: 100, arc: 1.7, moveFactor: 0.95, windup: 0.07, knock: 90,
    guard: { after: 0.28, arc: 1.15, moveFactor: 0.75, returns: 0.8 },
    how: 'Tippen schlägt zu, halten blockt Schüsse',
    info: 'Tippen schlägt. Halten blockt und schickt seine Schüsse zu ihm zurück. Gegen Rammen hilft es nicht.',
  },
  chainsaw: {
    name: 'Kettensäge', slot: 'melee', kind: 'melee', price: 10, loud: true, saw: true,
    damage: 5, rate: 11, range: 84, arc: 1.1, moveFactor: 0.62, carry: 0.85, windup: 0, knock: 0,
    how: 'Dranbleiben! Die Säge schadet, solange du hältst',
    info: 'Der meiste Schaden von allen, solange du dranbleibst. Sie ist schwer und macht dich langsam.',
  },
  // Hilfsmittel (laden nach)
  bomb: {
    name: 'Bombe', slot: 'gadget', kind: 'throw', price: 0, loud: true,
    damage: 42, blast: 135, minRange: 60, range: 460, flight: 0.5, fuse: 0.3, recharge: 10,
    selfFactor: 0.5, moveFactor: 1, knock: 260,
    info: 'Knackt Schild und Kisten. Tut dir selbst auch weh, aber nur halb.',
  },
  smoke: {
    name: 'Rauchgranate', slot: 'gadget', kind: 'throw', price: 5, loud: false, smoke: 7,
    blast: 190, minRange: 60, range: 460, flight: 0.5, fuse: 0.05, recharge: 8, moveFactor: 1,
    how: 'Wirf den Rauch zwischen euch und lauf um ihn herum',
    info: 'Im Rauch verliert KOBOLT dich aus den Augen. Perfekt, um hinter sein Schild zu kommen.',
  },
  medkit: {
    name: 'Medkit', slot: 'gadget', kind: 'heal', price: 8, loud: false,
    heal: 50, use: 1.4, recharge: 12, moveFactor: 0.45,
    how: 'Erst in Deckung, dann Feuer tippen',
    info: 'Gibt 50 Energie zurück. Dabei bist du gut eine Sekunde wehrlos.',
  },
  frost: {
    name: 'Froststrahl', slot: 'gadget', kind: 'beam', price: 10, loud: false,
    dps: 7, freeze: 0.6, thaw: 2.8, slow: 0.65, drain: 2.6, recharge: 10, range: 430, moveFactor: 0.85, knock: 0,
    how: 'Auf ihn halten, bis er lahm wird',
    info: 'KOBOLT wird zäh wie Kaugummi: läuft, dreht und schießt viel langsamer. Geht auch durchs Schild.',
  },
};

export const SLOTS = ['primary', 'secondary', 'melee', 'gadget'];
export const SLOT_NAMES = { primary: 'Primär', secondary: 'Sekundär', melee: 'Nahkampf', gadget: 'Hilfsmittel' };
export const START_LOADOUT = { primary: 'rifle', secondary: 'pistol', melee: 'scythe', gadget: 'bomb' };

// Aufgaben. Nach dem Abschluss beginnt jede von vorn, auf allen Stufen zählen sie gleich.
export const TASKS = [
  { id: 'eliminations', goal: 15, keys: 3, text: 'KOBOLT eliminieren' },
  { id: 'wins', goal: 2, keys: 2, text: 'Runden gewinnen' },
  { id: 'rounds', goal: 5, keys: 1, text: 'Runden spielen, Sieg egal' },
];

// Die Stufe ändert nur Reaktionszeit, Zielgenauigkeit und Schaden des Roboters.
// lead: wie gut er die Laufrichtung vorausberechnet (0 = gar nicht, 1 = perfekt).
export const DIFFICULTY = {
  leicht: { name: 'Leicht', reaction: 0.5, aimError: 0.17, lead: 0, damage: 0.75 },
  normal: { name: 'Normal', reaction: 0.32, aimError: 0.095, lead: 0.4, damage: 1.1 },
  schwer: { name: 'Schwer', reaction: 0.17, aimError: 0.05, lead: 0.8, damage: 2.15 },
};
export const DIFFICULTY_ORDER = ['leicht', 'normal', 'schwer'];

export const ROBOT = {
  radius: 32,
  height: 108,
  muzzle: 62, // Höhe der Kanone
  shieldArc: 0.95, // halber Öffnungswinkel des Frontschilds
  dodge: { speed: 620, time: 0.2, cooldown: 1.5 },
  burst: { windup: 0.38, interval: 0.14, speed: 470, damage: 9, bulletRadius: 8, range: 1000 },
  heavy: { windup: 0.95, lock: 0.32, speed: 760, damage: 26, bulletRadius: 15, range: 1300 },
  charge: { windup: 0.8, lock: 0.3, speed: 720, distance: 620, damage: 30, stun: 1.6, cooldown: 2.4 },
  swing: { windup: 0.42, reach: 104, arc: 1.25, damage: 20, recover: 0.5 },
};

// Die fünf Kämpfe. keep: Wunschabstand zum Spieler, turn: Drehgeschwindigkeit,
// attacks: Gewichte der Angriffe, shots: Schüsse pro Salve, rest: Pause zwischen Angriffen.
export const FORMS = [
  {
    version: '1.0', title: 'Werkseinstellung', hp: 290, speed: 120, turn: 6, keep: [260, 420],
    attacks: { burst: 1 }, shots: 3, rest: [0.9, 1.4],
    hint: 'Läuft. Schießt. Mehr kann er noch nicht.',
  },
  {
    version: '2.0', title: 'Turbo-Update', hp: 240, speed: 225, turn: 9, keep: [280, 460],
    attacks: { burst: 1 }, shots: 4, rest: [0.6, 1.1], dodge: true,
    hint: 'Weicht aus! Danach braucht er kurz Pause. Schnelle Kugeln treffen ihn besser.',
  },
  {
    version: '3.0', title: 'Schild-Update', hp: 230, speed: 125, turn: 1.6, keep: [170, 320],
    attacks: { burst: 1.5, heavy: 1 }, shots: 4, rest: [0.7, 1.2], shield: true,
    hint: 'Vorne dicht! Bombe aufs Schild oder ab hinter ihn.', hintNoBomb: 'Vorne dicht! Lauf um ihn herum und triff ihn von hinten.',
  },
  {
    version: '4.0', title: 'Rammbock-Update', hp: 330, speed: 205, turn: 5, keep: [0, 60],
    attacks: { charge: 1 }, shots: 0, rest: [0.35, 0.7], melee: true,
    hint: 'Rote Bahn = weg da! Knallt er gegen die Wand, ist er kurz platt.',
  },
  {
    version: '5.0', title: 'Alles-auf-einmal-Update', hp: 370, speed: 170, turn: 1.9, keep: [140, 330],
    attacks: { burst: 1.5, heavy: 1, charge: 1.4 }, shots: 4, rest: [0.6, 1.1],
    dodge: true, shield: true, melee: true, broken: true,
    hint: 'Er kann alles, aber er fällt fast auseinander. Gib ihm den Rest!',
  },
];

// Bauteile. C = Container (hält alles aus), R = Rampe, K = Kiste mit Energie.
// Eine Rampe steigt in Richtung `up` von 0 auf Containerhöhe. Container und Rampen liegen im 50er-Raster,
// damit KOBOLTs Wegkarte sie genau trifft. Alles ist punktsymmetrisch, beide Seiten sind gleich gut.
export const TOP = 115; // Höhe der Container: 2,3 m
export const STEP_UP = 34; // so hohe Kanten steigt man einfach hinauf
const C = (x, y, w, h) => ({ x, y, w, h, solid: true, height: TOP });
const R = (x, y, w, h, up) => ({ x, y, w, h, solid: true, height: TOP, up });
const K = (x, y, w = 74, h = 74) => ({ x, y, w, h, solid: false, hp: 60, height: 96 });
export const MAP = {
  playerStart: { x: 170, y: 500 },
  robotStart: { x: 1330, y: 500 },
  covers: [
    C(650, 450, 200, 100), R(450, 450, 200, 100, '+x'), R(850, 450, 200, 100, '-x'), // Mitte, von beiden Seiten
    C(350, 200, 200, 100), R(550, 200, 200, 100, '-x'),
    C(950, 700, 200, 100), R(750, 700, 200, 100, '+x'),
    C(300, 750, 100, 150), R(300, 550, 100, 200, '+y'),
    C(1100, 100, 100, 150), R(1100, 250, 100, 200, '-y'),
    K(520, 740), K(594, 740), K(906, 186), K(832, 186),
    K(636, 636), K(790, 290),
    K(180, 230), K(1246, 696),
  ],
};
