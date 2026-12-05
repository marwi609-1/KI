/*
 * Giraffe anatomy: skeleton (rest pose) and the sculpted soft-tissue volume.
 * Units are metres. Rest pose: standing square, x = forward, y = up,
 * z = the animal's right side. Proportions follow an adult giraffe of
 * ~5 m total height (withers ~3.2 m, croup ~2.6 m, legs ~1.8 m to elbow).
 */
(function (G) {
  'use strict';
  const { ellipsoid: E, capsule: C } = G.SDF;

  const deg = Math.PI / 180;
  const HEAD_SCALE = 1.12;
  const add = (a, b) => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
  const mul = (a, s) => [a[0] * s, a[1] * s, a[2] * s];
  const lerp3 = (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
  const ang2 = a => [Math.cos(a * deg), Math.sin(a * deg), 0];
  const perp2 = a => [-Math.sin(a * deg), Math.cos(a * deg), 0];

  function build() {
    const joints = {};
    const bones = [];   // {name, parent, head:[...], tail:[...]}
    function bone(name, parent, head, tail) {
      bones.push({ name, parent, head: head.slice(), tail: tail.slice() });
      joints[name] = head.slice();
    }

    /* ---------------- trunk ---------------- */
    const ROOT = [-0.1, 2.45, 0];
    bone('root', null, ROOT, [0.4, 2.45, 0]);
    bone('chest', 'root', ROOT, [0.8, 2.6, 0]);
    bone('hips', 'root', ROOT, [-0.9, 2.45, 0]);

    /* ---------------- neck ---------------- */
    const neckAngles = [49, 52, 55, 57, 59, 60, 61];
    const segLen = 0.296;
    const NJ = [[0.80, 2.86, 0]];
    for (let i = 0; i < 7; i++) NJ.push(add(NJ[i], mul(ang2(neckAngles[i]), segLen)));
    for (let i = 0; i < 7; i++) bone('neck' + i, i === 0 ? 'chest' : 'neck' + (i - 1), NJ[i], NJ[i + 1]);

    /* ---------------- head frame ---------------- */
    const headAng = -38;
    const HD = ang2(headAng), HN = perp2(headAng);
    const ATLAS = NJ[7];
    const H = (u, v, w) => add(add(add(ATLAS, mul(HD, u * HEAD_SCALE)), mul(HN, v * HEAD_SCALE)), [0, 0, (w || 0) * HEAD_SCALE]);
    bone('head', 'neck6', ATLAS, H(0.55, 0, 0));

    /* ---------------- tail ---------------- */
    const TJ = [[-1.27, 2.60, 0], [-1.40, 2.45, 0], [-1.48, 2.26, 0], [-1.52, 2.06, 0],
      [-1.545, 1.86, 0], [-1.56, 1.66, 0], [-1.565, 1.47, 0]];
    for (let i = 0; i < 6; i++) bone('tail' + i, i === 0 ? 'hips' : 'tail' + (i - 1), TJ[i], TJ[i + 1]);

    /* ---------------- legs ---------------- */
    const legs = {};
    for (const [S, s] of [['R', 1], ['L', -1]]) {
      const zf = s * 0.2, zh = s * 0.19;
      const F = {
        scapTop: [0.40, 3.02, s * 0.15], shoulder: [0.98, 2.30, zf], elbow: [0.70, 1.92, zf],
        carpus: [0.745, 1.02, zf], fetlock: [0.75, 0.27, zf], coffin: [0.86, 0.095, zf], toe: [0.985, 0.0, zf]
      };
      const Hh = {
        hip: [-0.92, 2.38, zh], stifle: [-0.68, 1.90, zh], hock: [-1.02, 1.20, zh],
        fetlock: [-0.98, 0.27, zh], coffin: [-0.87, 0.095, zh], toe: [-0.745, 0.0, zh]
      };
      bone('scap' + S, 'chest', F.scapTop, F.shoulder);
      bone('hum' + S, 'scap' + S, F.shoulder, F.elbow);
      bone('rad' + S, 'hum' + S, F.elbow, F.carpus);
      bone('mc' + S, 'rad' + S, F.carpus, F.fetlock);
      bone('pf' + S, 'mc' + S, F.fetlock, F.coffin);
      bone('hoofF' + S, 'pf' + S, F.coffin, F.toe);
      bone('fem' + S, 'hips', Hh.hip, Hh.stifle);
      bone('tib' + S, 'fem' + S, Hh.stifle, Hh.hock);
      bone('mt' + S, 'tib' + S, Hh.hock, Hh.fetlock);
      bone('ph' + S, 'mt' + S, Hh.fetlock, Hh.coffin);
      bone('hoofH' + S, 'ph' + S, Hh.coffin, Hh.toe);
      legs['F' + S] = F; legs['H' + S] = Hh;
    }

    /* =============== soft tissue =============== */
    const P = [];
    const skin = (o) => o;
    const BODY = { fs: 1.0 };

    // --- trunk ---
    P.push(E([0.30, 2.47, 0], [0.82, 0.57, 0.41], { k: 0.1, bones: { chest: 1 }, mat: BODY, name: 'thorax',
      axes: [ang2(-9), perp2(-9)] }));
    P.push(E([-0.36, 2.39, 0], [0.70, 0.50, 0.43], { k: 0.18, bones: { chest: 0.45, hips: 0.55 }, mat: BODY, name: 'belly',
      axes: [ang2(7), perp2(7)] }));
    // bony landmarks that read through the skin
    for (const s of [1, -1]) {
      P.push(E([-0.66, 2.56, s * 0.29], [0.10, 0.07, 0.06], { k: 0.09, bones: { hips: 1 }, mat: BODY, name: 'hipPoint' }));
      P.push(E([-1.33, 2.30, s * 0.11], [0.07, 0.08, 0.07], { k: 0.08, bones: { hips: 1 }, mat: BODY, name: 'pinBone' }));
      P.push(E([0.05, 2.25, s * 0.36], [0.45, 0.30, 0.08], { k: 0.16, bones: { chest: 1 }, mat: BODY, name: 'ribs',
        axes: [ang2(-4), perp2(-4)] }));
    }
    P.push(E([-0.95, 2.36, 0], [0.46, 0.31, 0.31], { k: 0.16, bones: { hips: 1 }, mat: BODY, name: 'croup',
      axes: [ang2(-20), perp2(-20)] }));
    P.push(C([0.50, 3.07, 0], [-1.02, 2.50, 0], [0.25, 0.16], [0.18, 0.24],
      { up: [0, 1, 0], k: 0.2, bones: { chest: 1 }, bonesB: { hips: 1 }, mat: BODY, name: 'topline' }));
    P.push(E([0.42, 3.0, 0], [0.48, 0.32, 0.17], { k: 0.14, bones: { chest: 1 }, mat: BODY, name: 'withers',
      axes: [ang2(-26), perp2(-26)] }));
    P.push(E([1.02, 2.24, 0], [0.22, 0.28, 0.27], { k: 0.16, bones: { chest: 1 }, mat: BODY, name: 'brisket' }));

    // --- neck ---
    const dv = [0.46, 0.39, 0.33, 0.285, 0.248, 0.214, 0.184, 0.158];
    const lat = [0.30, 0.25, 0.212, 0.182, 0.16, 0.14, 0.122, 0.106];
    const nb = i => i < 0 ? 'chest' : i > 6 ? 'head' : 'neck' + i;
    for (let i = 0; i < 7; i++) {
      const fsA = 1.15 + i * 0.12, fsB = 1.15 + (i + 1) * 0.12;
      P.push(C(NJ[i], NJ[i + 1], [dv[i], lat[i]], [dv[i + 1], lat[i + 1]], {
        up: perp2(neckAngles[i]), k: i < 2 ? 0.14 : 0.1,
        bones: { [nb(i - 1)]: 0.5, [nb(i)]: 0.5 }, bonesB: { [nb(i)]: 0.5, [nb(i + 1)]: 0.5 },
        mat: { fs: (fsA + fsB) / 2 }, name: 'neck' + i
      }));
    }
    P.push(E([1.0, 2.80, 0], [0.38, 0.40, 0.28], { k: 0.2, bones: { chest: 0.6, neck0: 0.4 }, mat: { fs: 1.1 },
      axes: [ang2(50), perp2(50)], name: 'neckbase' }));
    // mane: a low bristly ridge along the dorsal neck
    for (let i = 1; i < 7; i++) {
      const a = add(NJ[i], mul(perp2(neckAngles[i]), dv[i] - 0.005));
      const b = add(NJ[i + 1], mul(perp2(neckAngles[Math.min(i + 1, 6)]), dv[i + 1] - 0.005));
      P.push(C(a, b, [0.085, 0.026], [0.075, 0.022], {
        up: perp2(neckAngles[i]), k: 0.025,
        bones: { [nb(i - 1)]: 0.5, [nb(i)]: 0.5 }, bonesB: { [nb(i)]: 0.5, [nb(i + 1)]: 0.5 },
        mat: { mane: 1, fs: 2 }, name: 'mane' + i
      }));
    }

    // --- head ---
    const HB = { head: 1 };
    const HM = { fs: 2.6 };
    const hAx = [HD, HN];
    const HS = HEAD_SCALE;
    const hr = r => r.map(x => x * HS);
    const hE = (u, v, w, r, o) => P.push(E(H(u, v, w), hr(r), Object.assign({ axes: hAx, bones: HB }, o)));
    const hC = (a, b, ra, rb, o) => P.push(C(H(...a), H(...b), hr(ra), hr(rb), Object.assign({ up: HN, bones: HB }, o)));
    hE(0.07, 0.055, 0, [0.145, 0.12, 0.118], { k: 0.08 * HS, mat: HM, name: 'cranium' });
    hE(-0.02, 0.01, 0, [0.10, 0.11, 0.088], { k: 0.09 * HS, bones: { head: 0.7, neck6: 0.3 }, mat: HM, name: 'poll' });
    hE(0.0, -0.085, 0, [0.11, 0.075, 0.075], { k: 0.08 * HS, bones: { head: 0.6, neck6: 0.4 }, mat: HM, name: 'throat' });
    hE(0.21, 0.075, 0, [0.13, 0.075, 0.095], { k: 0.07 * HS, mat: HM, name: 'forehead' });
    hC([0.22, 0.035, 0], [0.48, 0.0, 0], [0.088, 0.072], [0.068, 0.056], { k: 0.07 * HS, mat: { fs: 3.0, pat: 0.55 }, name: 'face' });
    hE(0.27, 0.115, 0, [0.05, 0.035, 0.035], { k: 0.04 * HS, mat: HM, name: 'boss' });
    hE(0.52, -0.04, 0, [0.08, 0.075, 0.066], { k: 0.06 * HS, mat: { fs: 3, pat: 0.0, nose: 0.15 }, name: 'muzzle' });
    hE(0.585, -0.062, 0, [0.055, 0.055, 0.062], { k: 0.04 * HS, mat: { pat: 0, nose: 0.6 }, name: 'upperlip' });
    hE(0.525, -0.118, 0, [0.065, 0.034, 0.045], { k: 0.03 * HS, mat: { pat: 0, nose: 0.55 }, name: 'lowerlip' });
    for (const s of [1, -1]) {
      hE(0.12, -0.045, s * 0.055, [0.14, 0.085, 0.056], { k: 0.07 * HS, mat: HM, name: 'cheek' });
      hC([0.03, -0.085, s * 0.05], [0.47, -0.095, s * 0.018], [0.05, 0.032], [0.036, 0.028], { k: 0.05 * HS, mat: { fs: 3, pat: 0.4 }, name: 'jaw' });
      hE(0.165, 0.065, s * 0.083, [0.05, 0.035, 0.03], { k: 0.035 * HS, mat: HM, name: 'brow' });
      hE(0.14, 0.03, s * 0.07, [0.055, 0.045, 0.032], { k: 0.035 * HS, mat: HM, name: 'orbit' });
      // ossicones with tufted tips
      hC([0.05, 0.12, s * 0.052], [-0.025, 0.262, s * 0.088], [0.033, 0.033], [0.029, 0.029], { k: 0.035 * HS, mat: { fs: 3.5, pat: 0.3 }, name: 'ossicone' });
      hE(-0.03, 0.272, s * 0.09, [0.042, 0.04, 0.04], { k: 0.025 * HS, mat: { hair: 1, pat: 0 }, name: 'ossitip' });
    }

    // --- tail ---
    const tr = [0.05, 0.036, 0.028, 0.022, 0.018, 0.015, 0.012];
    for (let i = 0; i < 6; i++) {
      P.push(C(TJ[i], TJ[i + 1], tr[i], tr[i + 1], {
        up: [1, 0, 0], k: i === 0 ? 0.07 : 0.02,
        bones: { [i === 0 ? 'hips' : 'tail' + (i - 1)]: 0.5, ['tail' + i]: 0.5 },
        bonesB: { ['tail' + i]: 0.5, ['tail' + Math.min(i + 1, 5)]: 0.5 },
        mat: { fs: 2.4, pat: i < 2 ? 0.8 : 0.4 }, name: 'tail' + i
      }));
    }
    P.push(C([-1.562, 1.62, 0], [-1.572, 1.06, 0], [0.03, 0.03], [0.045, 0.04], { up: [1, 0, 0], k: 0.05, bones: { tail5: 1 }, mat: { hair: 1, pat: 0 }, name: 'tuft' }));
    P.push(E([-1.57, 1.22, 0], [0.05, 0.17, 0.045], { k: 0.06, bones: { tail5: 1 }, mat: { hair: 1, pat: 0 }, name: 'tuftBody' }));

    // --- legs ---
    for (const [S, s] of [['R', 1], ['L', -1]]) {
      const F = legs['F' + S], Hh = legs['H' + S];
      const z = F.shoulder[2], zh = Hh.hip[2];
      const fw = [1, 0, 0];
      const LEG = { fs: 1.7 }, LOW = { fs: 2.6 };
      const bn = n => n + S;
      // shoulder & upper arm
      P.push(C([0.42, 3.0, s * 0.12], [0.96, 2.36, s * 0.19], [0.14, 0.07], [0.15, 0.1],
        { up: perp2(-50), k: 0.12, bones: { [bn('scap')]: 0.6, chest: 0.4 }, bonesB: { [bn('scap')]: 0.8, [bn('hum')]: 0.2 }, mat: BODY, name: 'scapula' }));
      P.push(E([1.0, 2.33, s * 0.2], [0.12, 0.12, 0.1], { k: 0.1, bones: { [bn('hum')]: 0.5, [bn('scap')]: 0.5 }, mat: BODY, name: 'ptshoulder' }));
      P.push(C([0.47, 2.95, s * 0.21], [0.88, 2.42, s * 0.27], [0.035, 0.03], [0.05, 0.04],
        { up: [0, 0, 1], k: 0.08, bones: { [bn('scap')]: 0.85, chest: 0.15 }, mat: BODY, name: 'scapSpine' }));
      P.push(E([0.86, 2.38, s * 0.27], [0.13, 0.17, 0.07], { k: 0.09, bones: { [bn('scap')]: 0.4, [bn('hum')]: 0.6 }, mat: BODY,
        axes: [ang2(-60), perp2(-60)], name: 'deltoid' }));
      P.push(E([0.74, 2.10, s * 0.21], [0.2, 0.22, 0.13], { k: 0.12, bones: { [bn('hum')]: 0.6, [bn('scap')]: 0.2, chest: 0.2 }, mat: BODY,
        axes: [ang2(-55), perp2(-55)], name: 'triceps' }));
      // forearm
      P.push(E([0.66, 1.97, z], [0.08, 0.09, 0.07], { k: 0.06, bones: { [bn('hum')]: 0.5, [bn('rad')]: 0.5 }, mat: LEG, name: 'olecranon' }));
      P.push(C(F.elbow, F.carpus, [0.135, 0.105], [0.062, 0.056], { up: fw, k: 0.07, bones: { [bn('rad')]: 1 }, mat: LEG, name: 'forearm' }));
      P.push(E([0.78, 1.64, z], [0.08, 0.25, 0.075], { k: 0.07, bones: { [bn('rad')]: 1 }, mat: LEG, name: 'forearmMuscle' }));
      P.push(E([0.748, 1.0, z], [0.07, 0.085, 0.064], { k: 0.04, bones: { [bn('rad')]: 0.5, [bn('mc')]: 0.5 }, mat: LOW, name: 'carpus' }));
      P.push(C(F.carpus, F.fetlock, [0.05, 0.045], [0.045, 0.042], { up: fw, k: 0.04, bones: { [bn('mc')]: 1 }, mat: LOW, name: 'cannonF' }));
      P.push(C([0.705, 0.95, z], [0.712, 0.33, z], 0.03, 0.028, { up: fw, k: 0.03, bones: { [bn('mc')]: 1 }, mat: LOW, name: 'tendonF' }));
      P.push(E([0.745, 0.255, z], [0.068, 0.07, 0.06], { k: 0.035, bones: { [bn('mc')]: 0.5, [bn('pf')]: 0.5 }, mat: LOW, name: 'fetlockF' }));
      P.push(C(F.fetlock, F.coffin, 0.048, 0.056, { up: fw, k: 0.03, bones: { [bn('pf')]: 1 }, mat: LOW, name: 'pasternF' }));
      P.push(E([0.895, 0.055, z], [0.122, 0.085, 0.074], { k: 0.025, bones: { [bn('hoofF')]: 1 }, mat: { hoof: 1, pat: 0 },
        axes: [ang2(-22), perp2(-22)], cut: { n: [0, 1, 0], d: 0.0, k: 0.006 }, name: 'hoofF' }));

      // hind: thigh, gaskin, hock
      P.push(C([-0.98, 2.48, s * 0.17], [-0.70, 1.95, s * 0.2], [0.26, 0.17], [0.15, 0.12],
        { up: perp2(-62), k: 0.14, bones: { hips: 0.7, [bn('fem')]: 0.3 }, bonesB: { [bn('fem')]: 0.9, hips: 0.1 }, mat: BODY, name: 'thigh' }));
      P.push(C([-1.28, 2.42, s * 0.12], [-1.04, 1.55, s * 0.15], [0.16, 0.13], [0.07, 0.06],
        { up: perp2(-75), k: 0.1, bones: { hips: 0.6, [bn('fem')]: 0.4 }, bonesB: { [bn('tib')]: 1 }, mat: BODY, name: 'hamstring' }));
      P.push(E([-0.66, 1.92, s * 0.2], [0.11, 0.12, 0.1], { k: 0.1, bones: { [bn('fem')]: 0.6, [bn('tib')]: 0.4 }, mat: LEG, name: 'stifle' }));
      P.push(C(Hh.stifle, Hh.hock, [0.15, 0.11], [0.058, 0.05], { up: fw, k: 0.07, bones: { [bn('tib')]: 1 }, mat: LEG, name: 'gaskin' }));
      P.push(C([-0.88, 1.75, zh], [-1.09, 1.32, zh], 0.04, 0.03, { up: fw, k: 0.05, bones: { [bn('tib')]: 1 }, mat: LEG, name: 'achilles' }));
      P.push(E([-1.01, 1.18, zh], [0.07, 0.08, 0.06], { k: 0.04, bones: { [bn('tib')]: 0.5, [bn('mt')]: 0.5 }, mat: LOW, name: 'hock' }));
      P.push(C([-1.03, 1.2, zh], [-1.10, 1.30, zh], 0.045, 0.04, { up: fw, k: 0.035, bones: { [bn('mt')]: 1 }, mat: LOW, name: 'calcaneus' }));
      P.push(C(Hh.hock, Hh.fetlock, [0.05, 0.044], [0.045, 0.042], { up: fw, k: 0.04, bones: { [bn('mt')]: 1 }, mat: LOW, name: 'cannonH' }));
      P.push(C([-1.065, 1.12, zh], [-1.02, 0.33, zh], 0.03, 0.028, { up: fw, k: 0.03, bones: { [bn('mt')]: 1 }, mat: LOW, name: 'tendonH' }));
      P.push(E([-0.985, 0.255, zh], [0.068, 0.07, 0.06], { k: 0.035, bones: { [bn('mt')]: 0.5, [bn('ph')]: 0.5 }, mat: LOW, name: 'fetlockH' }));
      P.push(C(Hh.fetlock, Hh.coffin, 0.048, 0.056, { up: fw, k: 0.03, bones: { [bn('ph')]: 1 }, mat: LOW, name: 'pasternH' }));
      P.push(E([-0.835, 0.055, zh], [0.122, 0.085, 0.074], { k: 0.025, bones: { [bn('hoofH')]: 1 }, mat: { hoof: 1, pat: 0 },
        axes: [ang2(-22), perp2(-22)], cut: { n: [0, 1, 0], d: 0.0, k: 0.006 }, name: 'hoofH' }));
    }

    return {
      bones, joints, legs, prims: P,
      neck: { joints: NJ, angles: neckAngles },
      head: { atlas: ATLAS, dir: HD, up: HN, local: H },
      tail: TJ
    };
  }

  // material channels carried per vertex (see material.js)
  const MAT_KEYS = [
    { name: 'hoof', def: 0 }, { name: 'hair', def: 0 }, { name: 'mane', def: 0 }, { name: 'nose', def: 0 },
    { name: 'fs', def: 1 }, { name: 'pat', def: 1 }, { name: 'spare0', def: 0 }, { name: 'spare1', def: 0 }
  ];

  G.Anatomy = { build, MAT_KEYS };
})(window.GIRAFFE = window.GIRAFFE || {});
