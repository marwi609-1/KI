/*
 * Walking: world-space footfall planning + analytic leg IK.
 *
 * Gait: lateral-sequence walk with a short limb phase, so the hind and fore
 * leg of the same side move almost together (the giraffe's near-pace look).
 * Feet are planted in world space (no sliding); swing feet follow a planned
 * arc to a predicted landing spot.
 *
 * Hind leg: femur, tibia, metatarsus are solved as a pantograph (reciprocal
 * apparatus: femur and cannon rotate together), which reduces it to a
 * two-segment problem. Foreleg: scapula rotates with leg protraction, the
 * carpus folds by a phase-driven amount, then humerus + (radius/cannon) are
 * solved as two segments.
 */
(function (G) {
  'use strict';
  const V3 = THREE.Vector3, Q = THREE.Quaternion;
  const deg = Math.PI / 180;
  const UP = new V3(0, 1, 0);

  /* ---------- small helpers ---------- */
  function spline(keys) {
    // Catmull-Rom style Hermite curve through (t, v) keys
    const n = keys.length;
    const m = keys.map((k, i) => {
      if (i === 0 || i === n - 1) return 0;
      return (keys[i + 1][1] - keys[i - 1][1]) / (keys[i + 1][0] - keys[i - 1][0]);
    });
    return t => {
      if (t <= keys[0][0]) return keys[0][1];
      if (t >= keys[n - 1][0]) return keys[n - 1][1];
      let i = 1;
      while (t > keys[i][0]) i++;
      const t0 = keys[i - 1][0], t1 = keys[i][0], dt = t1 - t0;
      const u = (t - t0) / dt, u2 = u * u, u3 = u2 * u;
      return (2 * u3 - 3 * u2 + 1) * keys[i - 1][1] + (u3 - 2 * u2 + u) * dt * m[i - 1] +
        (-2 * u3 + 3 * u2) * keys[i][1] + (u3 - u2) * dt * m[i];
    };
  }
  const smooth = (a, b, x) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
  const minJerk = t => t * t * t * (10 - 15 * t + 6 * t * t);
  const frac = x => x - Math.floor(x);
  function rot2(x, y, a) { const c = Math.cos(a), s = Math.sin(a); return [x * c - y * s, x * s + y * c]; }
  function softLen(d, L) {
    const ds = 0.985 * L;
    if (d <= ds) return d;
    return ds + (L - ds) * (1 - Math.exp(-(d - ds) / (L - ds)));
  }
  // smooth 1D noise
  function noise1(x, seed) {
    const i = Math.floor(x), f = x - i;
    const h = n => { const s = Math.sin((n + seed * 57.13) * 127.1) * 43758.5453; return s - Math.floor(s); };
    const u = f * f * (3 - 2 * f);
    return (h(i) * (1 - u) + h(i + 1) * u) * 2 - 1;
  }

  /* ---------- gait curves (normalised phase) ---------- */
  // stance (sigma in [0,1)): heel lift at breakover, fetlock sinks under load
  const stanceHeel = s => 38 * smooth(0.72, 1.0, s);
  const stanceFetlock = s => -11 * Math.sin(Math.PI * Math.min(1, s / 0.85));
  // swing (tau in [0,1))
  const swingHeel = spline([[0, 38], [0.18, 92], [0.38, 104], [0.62, 58], [0.84, 8], [0.95, -4], [1, 0]]);
  const swingPastern = spline([[0, 92], [0.18, 128], [0.38, 140], [0.62, 104], [0.84, 64], [0.95, 56], [1, 58]]);
  const swingCarpus = spline([[0, 14], [0.2, 62], [0.4, 72], [0.62, 38], [0.82, 6], [1, 0]]);
  const swingLiftH = spline([[0, 0], [0.15, 0.07], [0.4, 0.16], [0.68, 0.12], [0.88, 0.035], [1, 0]]);
  const swingLiftF = spline([[0, 0], [0.15, 0.10], [0.38, 0.24], [0.62, 0.19], [0.86, 0.05], [1, 0]]);
  const swingFwd = t => minJerk(smooth(0.04, 0.97, t) * 0.0 + Math.min(1, Math.max(0, (t - 0.04) / 0.93)));

  /* ---------- rotation from directions ---------- */
  const _m = new THREE.Matrix4();
  const _x = new V3(), _y = new V3(), _z = new V3();
  function basisQ(dir, lat, out) {
    _x.copy(dir).normalize();
    _z.copy(lat).addScaledVector(_x, -lat.dot(_x)).normalize();
    _y.crossVectors(_z, _x);
    _m.makeBasis(_x, _y, _z);
    return out.setFromRotationMatrix(_m);
  }

  class Locomotion {
    constructor(giraffe) {
      this.g = giraffe;
      const R = giraffe.rest;
      this.R = R;
      this.rootRest = R.root.head.clone();
      this.speed = 1.25;
      this.targetSpeed = 1.25;
      this.phase = 0.05;
      this.time = 0;
      this.pos = new V3(0, 0, 0);
      this.heading = 0;
      this.turnRate = 0;
      this.wander = true;
      this.qBody = new Q();
      this.qYaw = new Q();
      this.lookYaw = 0; this.lookPitch = 0;
      this.restQ = {};
      for (const name in R) {
        const r = R[name];
        const d = new V3().subVectors(r.tail, r.head);
        this.restQ[name] = basisQ(d, new V3(0, 0, 1), new Q());
      }
      this.legs = [];
      // phase offsets: hind leads the ipsilateral fore leg by ~0.17 of a stride
      const defs = [
        { name: 'HL', fore: false, S: 'L', off: 0.0 },
        { name: 'FL', fore: true, S: 'L', off: 0.17 },
        { name: 'HR', fore: false, S: 'R', off: 0.5 },
        { name: 'FR', fore: true, S: 'R', off: 0.67 }
      ];
      for (const d of defs) {
        const L = giraffe.anatomy.legs[(d.fore ? 'F' : 'H') + d.S];
        const leg = Object.assign({}, d, {
          J: {}, plant: new V3(), lift: new V3(), target: new V3(), stance: true,
          toe: new V3(), debugReach: 0
        });
        for (const k in L) leg.J[k] = new V3().fromArray(L[k]);
        // neutral toe position relative to the root projection, in body frame
        leg.neutral = new V3(leg.J.toe.x - this.rootRest.x + (d.fore ? 0.05 : -0.06), 0, leg.J.toe.z);
        const toeToCoffin = new V3().subVectors(leg.J.coffin, leg.J.toe);
        leg.cx = toeToCoffin.x; leg.cy = toeToCoffin.y;
        const pv = new V3().subVectors(leg.J.fetlock, leg.J.coffin);
        leg.Lp = Math.hypot(pv.x, pv.y);
        if (d.fore) {
          leg.h = this.len2(leg.J.shoulder, leg.J.elbow);
          leg.r = this.len2(leg.J.elbow, leg.J.carpus);
          leg.m = this.len2(leg.J.carpus, leg.J.fetlock);
          leg.kRest = this.ang2(leg.J.elbow, leg.J.carpus) - this.ang2(leg.J.carpus, leg.J.fetlock);
          leg.legAngRest = this.ang2(leg.J.scapTop, leg.J.fetlock);
          leg.scapVec = new V3().subVectors(leg.J.shoulder, leg.J.scapTop);
        } else {
          leg.a = this.len2(leg.J.hip, leg.J.stifle);
          leg.b = this.len2(leg.J.stifle, leg.J.hock);
          leg.c = this.len2(leg.J.hock, leg.J.fetlock);
          leg.delta = this.ang2(leg.J.hock, leg.J.fetlock) - this.ang2(leg.J.hip, leg.J.stifle);
          const re = leg.a + leg.c * Math.cos(leg.delta), im = leg.c * Math.sin(leg.delta);
          leg.A = Math.hypot(re, im);
          leg.eps = Math.atan2(im, re);
        }
        this.legs.push(leg);
      }
      this.tmp = { a: new V3(), b: new V3(), c: new V3(), q: new Q(), q2: new Q() };
      this.initFeet();
    }

    len2(a, b) { return Math.hypot(b.x - a.x, b.y - a.y); }
    ang2(a, b) { return Math.atan2(b.y - a.y, b.x - a.x); }

    get freq() { return 0.30 + 0.27 * this.speed; }         // strides per second
    get duty() { return Math.min(0.74, Math.max(0.58, 0.78 - 0.08 * this.speed)); }

    fwdAt(heading, out) { return out.set(Math.cos(heading), 0, -Math.sin(heading)); }

    /** Neutral (mid-stance) toe position for a leg when the body is at pos/heading. */
    neutralWorld(leg, pos, heading, out) {
      const c = Math.cos(heading), s = Math.sin(heading);
      // yaw rotation of (x, 0, z): x' = x c + z s ; z' = -x s + z c
      const n = leg.neutral;
      return out.set(pos.x + n.x * c + n.z * s, 0, pos.z - n.x * s + n.z * c);
    }

    /** Predict body ground position & heading dt seconds ahead. */
    predict(dt, outPos) {
      const hMid = this.heading + this.turnRate * dt * 0.5;
      this.fwdAt(hMid, outPos).multiplyScalar(this.speed * dt).add(this.pos);
      return this.heading + this.turnRate * dt;
    }

    initFeet() {
      const f = this.freq, beta = this.duty;
      const p = new V3();
      for (const leg of this.legs) {
        const lam = frac(this.phase + leg.off);
        leg.stance = lam < beta;
        const tMid = (beta / 2 - lam) / f;
        const h = this.predict(tMid, p);
        if (leg.stance) this.neutralWorld(leg, p, h, leg.plant);
        else this.neutralWorld(leg, p, h, leg.lift);
        leg.target.copy(leg.plant);
      }
    }

    update(dt) {
      dt = Math.min(dt, 0.05);
      this.time += dt;
      const t = this.time;
      this.speed += (this.targetSpeed - this.speed) * Math.min(1, dt * 0.8);

      // ---- path: gentle wandering with a soft boundary ----
      if (this.wander) {
        let desired = 0.05 * noise1(t * 0.05, 1) + 0.03 * noise1(t * 0.13, 2);
        const dist = Math.hypot(this.pos.x, this.pos.z);
        if (dist > 30) {
          const toC = Math.atan2(this.pos.z, -this.pos.x);  // heading that points to origin
          let dh = toC - this.heading;
          dh = Math.atan2(Math.sin(dh), Math.cos(dh));
          desired += Math.max(-0.12, Math.min(0.12, dh * 0.15)) * smooth(30, 40, dist);
        }
        this.turnRate += (desired - this.turnRate) * Math.min(1, dt * 0.5);
      } else this.turnRate *= 0.95;
      this.heading += this.turnRate * dt;
      this.fwdAt(this.heading, this.tmp.a);
      this.pos.addScaledVector(this.tmp.a, this.speed * dt);

      const f = this.freq, beta = this.duty;
      this.phase += dt * f;
      const ph = this.phase;
      const amp = Math.min(1, this.speed / 1.2);

      // ---- body pose ----
      const TAU = Math.PI * 2;
      const bob = 0.018 * amp * Math.cos(TAU * 2 * (ph - 0.42));
      const sway = 0.025 * amp * Math.cos(TAU * (ph - 0.46));     // toward support side (left = -z)
      const roll = 1.4 * deg * amp * Math.cos(TAU * (ph - 0.40));
      const pitch = 0.6 * deg * amp * Math.sin(TAU * 2 * (ph - 0.42)) - 0.5 * deg;
      const yawWobble = 1.2 * deg * amp * Math.sin(TAU * (ph - 0.3));
      const root = this.g.bones.root;
      this.qYaw.setFromAxisAngle(UP, this.heading);
      const qr = this.tmp.q.setFromEuler(new THREE.Euler(roll, yawWobble, pitch, 'YZX'));
      this.qBody.copy(this.qYaw).multiply(qr);
      const lat = new V3(0, 0, 1).applyQuaternion(this.qYaw);
      const crouch = 0.02 * amp + 0.035 * Math.max(0, this.speed - 1.2);
      root.position.copy(this.pos).add(new V3(0, this.rootRest.y - crouch + bob, 0))
        .addScaledVector(lat, -sway);
      root.quaternion.copy(this.qBody);
      // spine: shoulders and hips counter-twist slightly with the lateral gait
      const twist = 1.2 * deg * amp * Math.cos(TAU * (ph - 0.42));
      this.g.bones.chest.quaternion.setFromEuler(new THREE.Euler(twist, -0.6 * deg * amp * Math.sin(TAU * (ph - 0.42)), 0));
      this.g.bones.hips.quaternion.setFromEuler(new THREE.Euler(-twist, 0.6 * deg * amp * Math.sin(TAU * (ph - 0.42)), 0));
      root.updateMatrixWorld(true);

      // ---- legs ----
      for (const leg of this.legs) this.updateLeg(leg, ph, f, beta);

      // ---- neck & head ----
      this.updateNeck(dt, ph, amp);
      this.updateTail(dt, ph, amp);
      this.updateEars(dt);
      this.updateBlink(dt);
      root.updateMatrixWorld(true);
    }

    updateLeg(leg, ph, f, beta) {
      const lam = frac(ph + leg.off);
      const toe = leg.toe;
      let heel, pastern, carpus = 0;
      if (lam < beta) {
        if (!leg.stance) {
          leg.stance = true; leg.plant.copy(leg.target);
          if (this.onFootfall) this.onFootfall(leg.plant, leg.fore);
        }
        const s = lam / beta;
        toe.copy(leg.plant);
        heel = stanceHeel(s);
        pastern = 58 + stanceFetlock(s) + heel * 0.95;
        if (leg.fore) carpus = 14 * smooth(0.82, 1.0, s);
      } else {
        if (leg.stance) { leg.stance = false; leg.lift.copy(leg.plant); }
        const tau = (lam - beta) / (1 - beta);
        const tl = (1 - lam) / f, tm = tl + beta / (2 * f);
        const p = this.tmp.c;
        const h = this.predict(tm, p);
        this.neutralWorld(leg, p, h, leg.target);
        const s = swingFwd(tau);
        toe.lerpVectors(leg.lift, leg.target, s);
        toe.y = (leg.fore ? swingLiftF(tau) : swingLiftH(tau)) * (0.85 + 0.25 * Math.min(1.4, this.speed / 1.25));
        heel = swingHeel(tau);
        pastern = swingPastern(tau);
        if (leg.fore) carpus = swingCarpus(tau) * (0.8 + 0.2 * Math.min(1.5, this.speed / 1.25));
      }
      this.solveLeg(leg, toe, heel * deg, pastern * deg, carpus * deg);
    }

    solveLeg(leg, toe, heel, pasternAng, carpusFlex) {
      const B = this.g.bones;
      const parentName = leg.fore ? 'chest' : 'hips';
      const parent = B[parentName];
      const pM = parent.matrixWorld;
      const pQ = parent.getWorldQuaternion(new Q());
      const R = this.R;
      const fwdB = new V3(1, 0, 0).applyQuaternion(pQ);
      const latB = new V3(0, 0, 1).applyQuaternion(pQ);
      const toW = p => p.clone().sub(R[parentName].head).applyMatrix4(pM);

      // hoof & pastern from the ground contact (heading frame on level ground)
      const fwdG = this.fwdAt(this.heading, new V3());
      const cH = Math.cos(heel), sH = Math.sin(heel);
      const cxr = leg.cx * cH + leg.cy * sH, cyr = -leg.cx * sH + leg.cy * cH;
      const coffin = toe.clone().addScaledVector(fwdG, cxr).addScaledVector(UP, cyr);
      const fet = coffin.clone()
        .addScaledVector(fwdG, -Math.cos(pasternAng) * leg.Lp)
        .addScaledVector(UP, Math.sin(pasternAng) * leg.Lp);

      let top, scapTop = null, qScap = null;
      if (leg.fore) {
        scapTop = toW(leg.J.scapTop);
        // scapula rotates with leg protraction about the body's lateral axis
        const v = fet.clone().sub(scapTop);
        const legAng = Math.atan2(v.dot(UP), v.dot(fwdB));
        const zeta = 0.42 * (legAng - leg.legAngRest);
        const qz = new Q().setFromAxisAngle(latB, zeta);
        const sv = leg.scapVec.clone().applyQuaternion(pQ).applyQuaternion(qz);
        top = scapTop.clone().add(sv);
        qScap = basisQ(sv, latB, new Q()).multiply(this.restQ['scap' + leg.S].clone().invert());
      } else {
        top = toW(leg.J.hip);
      }

      // leg plane
      const D = fet.clone().sub(top);
      const dist = D.length();
      D.divideScalar(dist);
      const Z = latB.clone().addScaledVector(D, -latB.dot(D)).normalize();
      const e1 = fwdB.clone().addScaledVector(Z, -fwdB.dot(Z)).normalize();
      const e2 = new V3().crossVectors(Z, e1);
      const to2 = p => [p.dot(e1), p.dot(e2)];
      const from2 = (x, y) => e1.clone().multiplyScalar(x).addScaledVector(e2, y);
      const [dx, dy] = to2(D);
      const baseAng = Math.atan2(dy, dx);

      let L1, L2, sign;
      let corr = 0;
      if (leg.fore && carpusFlex > 0) {
        // fold the carpus only as far as the shoulder-fetlock distance allows
        const Aneed = Math.max(0, dist / 0.95 - leg.h);
        const cosK = (Aneed * Aneed - leg.r * leg.r - leg.m * leg.m) / (2 * leg.r * leg.m);
        const kMax = cosK >= 1 ? 0 : cosK <= -1 ? Math.PI : Math.acos(cosK);
        carpusFlex = Math.max(0, Math.min(carpusFlex, kMax - leg.kRest));
      }
      if (leg.fore) {
        const kt = leg.kRest + carpusFlex;
        const re = leg.r + leg.m * Math.cos(-kt), im = leg.m * Math.sin(-kt);
        L1 = leg.h; L2 = Math.hypot(re, im); corr = Math.atan2(im, re); sign = -1;
      } else {
        L1 = leg.A; L2 = leg.b; corr = leg.eps; sign = 1;
      }
      const Lmax = L1 + L2;
      const d = Math.max(Math.abs(L1 - L2) + 0.02, softLen(dist, Lmax * 0.999));
      leg.debugReach = dist / Lmax;
      const cosA = (L1 * L1 + d * d - L2 * L2) / (2 * L1 * d);
      const alpha = Math.acos(Math.max(-1, Math.min(1, cosA)));
      const a1 = baseAng + sign * alpha;
      const d1 = [Math.cos(a1), Math.sin(a1)];
      const mid = [d1[0] * L1, d1[1] * L1];
      const end = [dx * d, dy * d];
      const d2 = [(end[0] - mid[0]) / L2, (end[1] - mid[1]) / L2];

      const joints = {};
      let dirs;
      if (leg.fore) {
        // humerus = d1; radius = rot(d2, -corr); cannon = rot(radius, -kt)
        const kt = leg.kRest + carpusFlex;
        const rad = rot2(d2[0], d2[1], -corr);
        const can = rot2(rad[0], rad[1], -kt);
        const E = top.clone().add(from2(d1[0] * leg.h, d1[1] * leg.h));
        const K = E.clone().add(from2(rad[0] * leg.r, rad[1] * leg.r));
        const F = K.clone().add(from2(can[0] * leg.m, can[1] * leg.m));
        dirs = [['hum', E.clone().sub(top)], ['rad', K.clone().sub(E)], ['mc', F.clone().sub(K)]];
        joints.F = F;
      } else {
        // femur = rot(d1, -eps); tibia = d2; metatarsus = rot(femur, delta)
        const fem = rot2(d1[0], d1[1], -corr);
        const mt = rot2(fem[0], fem[1], leg.delta);
        const K = top.clone().add(from2(fem[0] * leg.a, fem[1] * leg.a));
        const T = K.clone().add(from2(d2[0] * leg.b, d2[1] * leg.b));
        const F = T.clone().add(from2(mt[0] * leg.c, mt[1] * leg.c));
        dirs = [['fem', K.clone().sub(top)], ['tib', T.clone().sub(K)], ['mt', F.clone().sub(T)]];
        joints.F = F;
      }
      // if the fetlock fell short of its target (soft reach), carry the hoof with it
      const shift = joints.F.clone().sub(fet);
      const coffin2 = coffin.add(shift), toe2 = toe.clone().add(shift);
      dirs.push([leg.fore ? 'pf' : 'ph', coffin2.clone().sub(joints.F)]);
      dirs.push([leg.fore ? 'hoofF' : 'hoofH', toe2.clone().sub(coffin2)]);

      // write bone rotations (world -> local)
      let parentQ = pQ.clone();
      if (leg.fore) {
        const scap = B['scap' + leg.S];
        scap.quaternion.copy(parentQ).invert().multiply(qScap);
        parentQ = qScap;
      }
      const qW = new Q();
      for (const [nm, dir] of dirs) {
        const name = nm + leg.S;
        basisQ(dir, Z, qW).multiply(this.restQ[name].clone().invert());
        B[name].quaternion.copy(parentQ).invert().multiply(qW);
        parentQ = qW.clone();
      }
    }

    updateNeck(dt, ph, amp) {
      const B = this.g.bones, TAU = Math.PI * 2, t = this.time;
      // slow "look around" behaviour
      const lookYawT = 22 * deg * noise1(t * 0.07, 11) + 8 * deg * noise1(t * 0.23, 12);
      const lookPitchT = 6 * deg * noise1(t * 0.09, 13);
      this.lookYaw += (lookYawT - this.lookYaw) * Math.min(1, dt * 1.5);
      this.lookPitch += (lookPitchT - this.lookPitch) * Math.min(1, dt * 1.5);
      // neck swings forward/down with each fore-limb protraction (2x per stride)
      const nod = -amp * Math.cos(TAU * 2 * (ph - 0.02));
      const weights = [0.30, 0.22, 0.16, 0.12, 0.09, 0.07, 0.04];
      let total = 0;
      for (let i = 0; i < 7; i++) {
        const p = nod * 4.2 * deg * weights[i] / 0.3 * 0.45 + this.lookPitch * weights[i];
        const y = this.lookYaw * weights[i] * 0.8;
        total += p;
        B['neck' + i].quaternion.setFromEuler(new THREE.Euler(0, y, p, 'YZX'));
      }
      // head stabilises against the neck motion
      const hp = -total * 0.75 + this.lookPitch * 0.3;
      B.head.quaternion.setFromEuler(new THREE.Euler(
        3 * deg * noise1(t * 0.11, 14), this.lookYaw * 0.2, hp, 'YZX'));
    }

    updateTail(dt, ph, amp) {
      const B = this.g.bones, TAU = Math.PI * 2, t = this.time;
      // occasional fly swat
      if (!this.swat || t > this.swat.end) {
        if (Math.random() < dt * 0.12) this.swat = { start: t, end: t + 1.6, dir: Math.random() < 0.5 ? -1 : 1 };
      }
      let swat = 0;
      if (this.swat && t < this.swat.end) {
        const u = (t - this.swat.start) / 1.6;
        swat = this.swat.dir * Math.sin(u * Math.PI * 2) * Math.sin(u * Math.PI);
      }
      for (let i = 0; i < 6; i++) {
        const lag = i * 0.35;
        const side = (5 * amp * Math.sin(TAU * (ph - 0.2) - lag) + 3 * noise1(t * 0.4 - i * 0.2, 21) + 22 * swat * (i + 1) / 6) * deg;
        const fwd = -(i === 0 ? 5 : 1.5 * Math.sin(TAU * 2 * ph - lag) * amp) * deg;
        B['tail' + i].quaternion.setFromEuler(new THREE.Euler(side, 0, fwd, 'XYZ'));
      }
    }

    updateBlink(dt) {
      const t = this.time;
      if (this.nextBlink === undefined) this.nextBlink = 2;
      if (t > this.nextBlink) { this.blinkStart = t; this.nextBlink = t + 2.5 + Math.random() * 4.5; }
      let c = 0;
      if (this.blinkStart !== undefined) {
        const u = (t - this.blinkStart) / 0.22;
        if (u >= 0 && u < 1) c = Math.sin(u * Math.PI);
      }
      // cap axis tucked back into the socket when open, facing out when closed
      const ang = -1.05 + c * 2.55;
      for (const lid of this.g.eyelids) lid.rotation.set(ang, 0, 0);
    }

    updateEars(dt) {
      const t = this.time;
      for (const e of this.g.ears) {
        if (!e.flick || t > e.flick.end) {
          if (Math.random() < dt * 0.15) e.flick = { start: t, end: t + 0.45 };
        }
        let f = 0;
        if (e.flick && t < e.flick.end) f = Math.sin((t - e.flick.start) / 0.45 * Math.PI);
        const q = this.tmp.q2.setFromEuler(new THREE.Euler(
          0.25 * f + 0.1 * noise1(t * 0.3, e.side * 5),
          0.15 * noise1(t * 0.2, e.side * 7) - 0.3 * f,
          0.1 * noise1(t * 0.25, e.side * 9)));
        e.pivot.quaternion.copy(e.base).multiply(q);
      }
    }
  }

  G.Locomotion = Locomotion;
})(window.GIRAFFE = window.GIRAFFE || {});
