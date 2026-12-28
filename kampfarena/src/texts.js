// Alle Sprüche und Tipps. Kurz und locker.
export const TIPS = {
  burst: 'Bleib in Bewegung und lauf quer zu ihm. Seine Salven gehen dahin, wo du gerade warst. Springen hilft auch.',
  heavy: 'Rote Ziellinie heißt: dicker Schuss. Geh zur Seite, sobald sie dick wird. Und schieß, sein Schild ist dabei offen!',
  charge: 'Rote Bahn heißt: Er rennt gleich los. Lauf seitlich raus. Knallt er gegen einen Container, kannst du in Ruhe draufhauen.',
  swing: 'Roter Halbkreis heißt: Er haut gleich zu. Zwei Schritte zurück, dann bist du dran.',
  ownBomb: 'Das war deine eigene Bombe! Ziel weiter weg, der orange Kreis zeigt dir, wie groß es knallt.',
};
export const FORM_TIPS = {
  1: 'Kisten gehen kaputt, Container nie. Über die Rampen kommst du rauf: Von oben siehst du ihn früher, aber er dich auch.',
  2: 'Wenn KOBOLT gerade ausgewichen ist, kann er das kurz nicht mehr. Genau dann schießen!',
  3: 'Heb dir die Bombe fürs Schild auf. Oder lauf eng um ihn herum: Beim Schießen dreht er sich nur langsam.',
  4: 'Stell dich vor einen Container und warte auf die rote Bahn. Geh zur Seite, dann rammt er ihn und ist kurz platt. Rampen rennt er übrigens auch hoch!',
  5: 'Erst das Schild wegbomben, dann auf Abstand. Nach jedem Ausweichen und Rammen ist er kurz wehrlos.',
};
// Wenn keine Bombe dabei ist, passt der Tipp zum Hilfsmittel.
export const NO_BOMB_TIPS = {
  smoke: 'Wirf den Rauch vor ihn und lauf außen herum. Im Rauch dreht er sich nicht zu dir, dann triffst du ihn von hinten.',
  medkit: 'Lauf eng um ihn herum: Beim Schießen dreht er sich nur langsam. Heilen nur hinter einem Container.',
  frost: 'Frier ihn ein und lauf dann hinter ihn. Eiskalt dreht er sich kaum noch.',
};
export const ROBOT_LINES = {
  menu: ['Traust du dich?', 'Mein Rost ist älter als du.', 'Ich hab extra geölt.', 'Schrauben locker? Bei mir nie.'],
  win: ['War das schon alles?', 'Nächstes Mal ohne Augenbinde?', 'Ich hatte nicht mal volle Akkus.', 'Revanche? Ich warte.'],
  lose: ['Das … war ein Softwarefehler.', 'Wo ist mein linker Arm?', 'Okay. Du bist gut. Sag es keinem.', 'Ich will meinen Mechaniker sprechen.'],
};
export const COACH = {
  move: { touch: 'Linker Daumen: Zieh hier und lauf los', mouse: 'Lauf mit W A S D' },
  look: { touch: 'Rechter Daumen: Wisch hier, um dich umzuschauen', mouse: 'Klick ins Bild und schau dich mit der Maus um' },
  shoot: { touch: 'Feuer-Stick halten = schießen. Dabei ziehen = zielen', mouse: 'Maustaste halten = schießen' },
  switch: { touch: 'Andere Waffe? Tipp rechts auf ein Bild', mouse: 'Andere Waffe? Tasten 1 bis 4' },
  bomb: { touch: 'Bombe antippen, Feuer-Stick halten, zielen, loslassen', mouse: 'Bombe: Taste 4, Maus halten, zielen, loslassen' },
};
export const SHOP_LINES = { short: (n) => (n === 1 ? 'Dir fehlt noch 1 Schlüssel' : `Dir fehlen noch ${n} Schlüssel`), worn: 'Hast du dabei', equip: 'Mitnehmen' };
export const pick = (list) => list[Math.floor(Math.random() * list.length)];
