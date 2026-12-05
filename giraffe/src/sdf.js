/*
 * Signed-distance sculpting + sparse surface-nets mesher.
 *
 * The giraffe is described as a smooth union of anatomical primitives
 * (ellipsoids and tapered elliptic capsules). The field is sampled on a
 * sparse brick grid that only touches the region near the surface, then
 * polygonised with surface nets and projected back onto the iso-surface.
 */
(function (G) {
  'use strict';

  const ELL = 0, CAP = 1;

  /* ---------- primitive construction ---------- */

  function norm3(v) {
    const l = Math.hypot(v[0], v[1], v[2]) || 1;
    return [v[0] / l, v[1] / l, v[2] / l];
  }
  function cross3(a, b) {
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  }
  function dot3(a, b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }

  /** Ellipsoid. axes: [ex, ey, ez] orthonormal (defaults to world). */
  function ellipsoid(c, r, opt) {
    opt = opt || {};
    let ex = [1, 0, 0], ey = [0, 1, 0], ez = [0, 0, 1];
    if (opt.axes) { ex = norm3(opt.axes[0]); ey = norm3(opt.axes[1]); ez = cross3(ex, ey); }
    return finish({
      type: ELL, c: c.slice(), r: r.slice(), ex, ey, ez,
      bc: c.slice(), br: Math.max(r[0], r[1], r[2])
    }, opt);
  }

  /**
   * Tapered capsule with elliptic cross-section.
   * ra/rb: [radius along `up`, radius along lateral] at a and b.
   */
  function capsule(a, b, ra, rb, opt) {
    opt = opt || {};
    if (typeof ra === 'number') ra = [ra, ra];
    if (typeof rb === 'number') rb = [rb, rb];
    const ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    const L = Math.hypot(ab[0], ab[1], ab[2]);
    const t = [ab[0] / L, ab[1] / L, ab[2] / L];
    let up = opt.up || [0, 0, 1];
    const ud = dot3(up, t);
    let n = [up[0] - ud * t[0], up[1] - ud * t[1], up[2] - ud * t[2]];
    if (Math.hypot(n[0], n[1], n[2]) < 1e-4) n = Math.abs(t[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0];
    n = norm3(n);
    const m = cross3(t, n);
    return finish({
      type: CAP, a: a.slice(), b: b.slice(), t, n, m, L, ra: ra.slice(), rb: rb.slice(),
      bc: [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2],
      br: L / 2 + Math.max(ra[0], ra[1], rb[0], rb[1])
    }, opt);
  }

  function finish(p, opt) {
    p.k = opt.k !== undefined ? opt.k : 0.05;
    p.op = opt.op || 'add';
    p.bones = opt.bones || null;    // {name: w} or at a-end for capsules
    p.bonesB = opt.bonesB || null;  // capsules: weights at b-end (lerped)
    p.mat = opt.mat || null;
    p.cut = opt.cut || null;        // {n:[..], d: off, k} keeps dot(p,n) >= d
    p.name = opt.name || '';
    return p;
  }

  /* ---------- evaluation ---------- */

  // scratch output of the last primitive evaluation (capsule parameter)
  let lastS = 0;

  function evalPrim(p, x, y, z) {
    let d;
    if (p.type === ELL) {
      const dx = x - p.c[0], dy = y - p.c[1], dz = z - p.c[2];
      const qx = dx * p.ex[0] + dy * p.ex[1] + dz * p.ex[2];
      const qy = dx * p.ey[0] + dy * p.ey[1] + dz * p.ey[2];
      const qz = dx * p.ez[0] + dy * p.ez[1] + dz * p.ez[2];
      const r = p.r;
      const ax = qx / r[0], ay = qy / r[1], az = qz / r[2];
      const k0 = Math.sqrt(ax * ax + ay * ay + az * az);
      const bx = ax / r[0], by = ay / r[1], bz = az / r[2];
      const k1 = Math.sqrt(bx * bx + by * by + bz * bz);
      d = k1 < 1e-9 ? -Math.min(r[0], r[1], r[2]) : k0 * (k0 - 1) / k1;
      lastS = 0;
    } else {
      const dx = x - p.a[0], dy = y - p.a[1], dz = z - p.a[2];
      let s = (dx * p.t[0] + dy * p.t[1] + dz * p.t[2]) / p.L;
      s = s < 0 ? 0 : s > 1 ? 1 : s;
      lastS = s;
      const px = dx - p.t[0] * s * p.L, py = dy - p.t[1] * s * p.L, pz = dz - p.t[2] * s * p.L;
      const qa = px * p.t[0] + py * p.t[1] + pz * p.t[2];
      const qn = px * p.n[0] + py * p.n[1] + pz * p.n[2];
      const qm = px * p.m[0] + py * p.m[1] + pz * p.m[2];
      const r1 = p.ra[0] + (p.rb[0] - p.ra[0]) * s;
      const r2 = p.ra[1] + (p.rb[1] - p.ra[1]) * s;
      const r0 = r1 < r2 ? r1 : r2;
      const ax = qa / r0, ay = qn / r1, az = qm / r2;
      const k0 = Math.sqrt(ax * ax + ay * ay + az * az);
      const bx = ax / r0, by = ay / r1, bz = az / r2;
      const k1 = Math.sqrt(bx * bx + by * by + bz * bz);
      d = k1 < 1e-9 ? -r0 : k0 * (k0 - 1) / k1;
    }
    if (p.cut) {
      const c = p.cut;
      const dp = c.d - (x * c.n[0] + y * c.n[1] + z * c.n[2]);
      d = smax(d, dp, c.k || 0.005);
    }
    return d;
  }

  function smin(a, b, k) {
    const h = Math.max(k - Math.abs(a - b), 0) / k;
    return Math.min(a, b) - h * h * k * 0.25;
  }
  function smax(a, b, k) { return -smin(-a, -b, k); }

  function evalList(list, x, y, z) {
    let f = 1e9;
    for (let i = 0; i < list.length; i++) {
      const p = list[i];
      const d = evalPrim(p, x, y, z);
      if (p.op === 'add') f = smin(f, d, p.k);
      else f = smax(f, -d, p.k);
    }
    return f;
  }

  function cullList(prims, cx, cy, cz, radius) {
    const out = [];
    for (let i = 0; i < prims.length; i++) {
      const p = prims[i];
      const dx = cx - p.bc[0], dy = cy - p.bc[1], dz = cz - p.bc[2];
      const dist = Math.sqrt(dx * dx + dy * dy + dz * dz) - p.br;
      if (dist < radius + p.k + 0.04) out.push(p);
    }
    return out;
  }

  /* ---------- sparse surface nets ---------- */

  function polygonize(prims, h, onProgress) {
    // bounds from primitive bounding spheres
    const lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9];
    for (const p of prims) {
      if (p.op !== 'add') continue;
      for (let a = 0; a < 3; a++) {
        lo[a] = Math.min(lo[a], p.bc[a] - p.br - 0.05);
        hi[a] = Math.max(hi[a], p.bc[a] + p.br + 0.05);
      }
    }
    const B = 8;
    const nc = [0, 1, 2].map(a => Math.ceil((hi[a] - lo[a]) / h)); // cells per axis
    const nb = nc.map(n => Math.ceil(n / B));
    const ncx = nb[0] * B, ncy = nb[1] * B, ncz = nb[2] * B;
    const S = B + 1;
    const brickR = Math.sqrt(3) * B * h * 0.5;
    const bricks = new Map();
    const bkey = (i, j, k) => (k * nb[1] + j) * nb[0] + i;

    // pass 1: find active bricks and sample them
    for (let bk = 0; bk < nb[2]; bk++)
      for (let bj = 0; bj < nb[1]; bj++)
        for (let bi = 0; bi < nb[0]; bi++) {
          const cx = lo[0] + (bi + 0.5) * B * h;
          const cy = lo[1] + (bj + 0.5) * B * h;
          const cz = lo[2] + (bk + 0.5) * B * h;
          const list = cullList(prims, cx, cy, cz, brickR);
          if (!list.length || !list.some(p => p.op === 'add')) continue;
          const dc = evalList(list, cx, cy, cz);
          if (Math.abs(dc) > brickR * 1.35 + h) continue;
          const vals = new Float32Array(S * S * S);
          let neg = 0, pos = 0;
          for (let k = 0; k < S; k++)
            for (let j = 0; j < S; j++)
              for (let i = 0; i < S; i++) {
                const v = evalList(list,
                  lo[0] + (bi * B + i) * h,
                  lo[1] + (bj * B + j) * h,
                  lo[2] + (bk * B + k) * h);
                vals[(k * S + j) * S + i] = v;
                if (v < 0) neg++; else pos++;
              }
          if (!neg || !pos) continue;
          bricks.set(bkey(bi, bj, bk), {
            bi, bj, bk, list, vals, verts: new Int32Array(B * B * B).fill(-1)
          });
        }

    // pass 2: one vertex per surface cell
    const pos = [], nrm = [], vbrick = [];
    const cornerOff = [];
    for (let c = 0; c < 8; c++) cornerOff.push([c & 1, (c >> 1) & 1, (c >> 2) & 1]);
    const edges = [[0, 1], [2, 3], [4, 5], [6, 7], [0, 2], [1, 3], [4, 6], [5, 7], [0, 4], [1, 5], [2, 6], [3, 7]];
    const cv = new Float64Array(8);
    const e = 0.25 * h;

    function grad(list, x, y, z) {
      const gx = evalList(list, x + e, y, z) - evalList(list, x - e, y, z);
      const gy = evalList(list, x, y + e, z) - evalList(list, x, y - e, z);
      const gz = evalList(list, x, y, z + e) - evalList(list, x, y, z - e);
      return [gx / (2 * e), gy / (2 * e), gz / (2 * e)];
    }

    for (const br of bricks.values()) {
      const { bi, bj, bk, list, vals, verts } = br;
      for (let k = 0; k < B; k++)
        for (let j = 0; j < B; j++)
          for (let i = 0; i < B; i++) {
            let mask = 0;
            for (let c = 0; c < 8; c++) {
              const o = cornerOff[c];
              const v = vals[((k + o[2]) * S + (j + o[1])) * S + (i + o[0])];
              cv[c] = v;
              if (v < 0) mask |= 1 << c;
            }
            if (mask === 0 || mask === 255) continue;
            let sx = 0, sy = 0, sz = 0, cnt = 0;
            for (const [c0, c1] of edges) {
              const a = cv[c0], b = cv[c1];
              if ((a < 0) === (b < 0)) continue;
              const t = a / (a - b);
              const o0 = cornerOff[c0], o1 = cornerOff[c1];
              sx += o0[0] + (o1[0] - o0[0]) * t;
              sy += o0[1] + (o1[1] - o0[1]) * t;
              sz += o0[2] + (o1[2] - o0[2]) * t;
              cnt++;
            }
            let x = lo[0] + (bi * B + i + sx / cnt) * h;
            let y = lo[1] + (bj * B + j + sy / cnt) * h;
            let z = lo[2] + (bk * B + k + sz / cnt) * h;
            // project onto the iso-surface (bounded Newton steps)
            for (let it = 0; it < 3; it++) {
              const d = evalList(list, x, y, z);
              const g = grad(list, x, y, z);
              const gg = g[0] * g[0] + g[1] * g[1] + g[2] * g[2];
              if (gg < 1e-8) break;
              let sx2 = d * g[0] / gg, sy2 = d * g[1] / gg, sz2 = d * g[2] / gg;
              const sl = Math.hypot(sx2, sy2, sz2);
              if (sl > 0.6 * h) { const f = 0.6 * h / sl; sx2 *= f; sy2 *= f; sz2 *= f; }
              x -= sx2; y -= sy2; z -= sz2;
            }
            const g = norm3(grad(list, x, y, z));
            verts[(k * B + j) * B + i] = pos.length / 3;
            pos.push(x, y, z);
            nrm.push(g[0], g[1], g[2]);
          }
    }

    function cellVert(ci, cj, ck) {
      if (ci < 0 || cj < 0 || ck < 0 || ci >= ncx || cj >= ncy || ck >= ncz) return -1;
      const br = bricks.get(bkey(ci >> 3, cj >> 3, ck >> 3));
      if (!br) return -1;
      return br.verts[((ck & 7) * B + (cj & 7)) * B + (ci & 7)];
    }

    // pass 3: quads across sign-changing edges
    const idx = [];
    const P = pos, N = nrm;
    function emitQuad(a, b, c, d) {
      if (a < 0 || b < 0 || c < 0 || d < 0) return;
      // choose the shorter diagonal
      const d1 = dist2(a, c), d2 = dist2(b, d);
      let tris = d1 <= d2 ? [[a, b, c], [a, c, d]] : [[a, b, d], [b, c, d]];
      for (const t of tris) {
        // orient against the field gradient
        const n = faceNormal(t[0], t[1], t[2]);
        const gn = (N[t[0] * 3] + N[t[1] * 3] + N[t[2] * 3]) * n[0] +
          (N[t[0] * 3 + 1] + N[t[1] * 3 + 1] + N[t[2] * 3 + 1]) * n[1] +
          (N[t[0] * 3 + 2] + N[t[1] * 3 + 2] + N[t[2] * 3 + 2]) * n[2];
        if (gn >= 0) idx.push(t[0], t[1], t[2]); else idx.push(t[0], t[2], t[1]);
      }
    }
    function dist2(a, b) {
      const dx = P[a * 3] - P[b * 3], dy = P[a * 3 + 1] - P[b * 3 + 1], dz = P[a * 3 + 2] - P[b * 3 + 2];
      return dx * dx + dy * dy + dz * dz;
    }
    function faceNormal(a, b, c) {
      const ux = P[b * 3] - P[a * 3], uy = P[b * 3 + 1] - P[a * 3 + 1], uz = P[b * 3 + 2] - P[a * 3 + 2];
      const vx = P[c * 3] - P[a * 3], vy = P[c * 3 + 1] - P[a * 3 + 1], vz = P[c * 3 + 2] - P[a * 3 + 2];
      return [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
    }

    for (const br of bricks.values()) {
      const { bi, bj, bk, vals } = br;
      for (let k = 0; k < B; k++)
        for (let j = 0; j < B; j++)
          for (let i = 0; i < B; i++) {
            const v0 = vals[(k * S + j) * S + i];
            const gi = bi * B + i, gj = bj * B + j, gk = bk * B + k;
            const vx = vals[(k * S + j) * S + i + 1];
            const vy = vals[(k * S + j + 1) * S + i];
            const vz = vals[((k + 1) * S + j) * S + i];
            if ((v0 < 0) !== (vx < 0))
              emitQuad(cellVert(gi, gj, gk), cellVert(gi, gj - 1, gk), cellVert(gi, gj - 1, gk - 1), cellVert(gi, gj, gk - 1));
            if ((v0 < 0) !== (vy < 0))
              emitQuad(cellVert(gi, gj, gk), cellVert(gi, gj, gk - 1), cellVert(gi - 1, gj, gk - 1), cellVert(gi - 1, gj, gk));
            if ((v0 < 0) !== (vz < 0))
              emitQuad(cellVert(gi, gj, gk), cellVert(gi - 1, gj, gk), cellVert(gi - 1, gj - 1, gk), cellVert(gi, gj - 1, gk));
          }
    }

    return {
      positions: new Float32Array(pos),
      normals: new Float32Array(nrm),
      indices: new Uint32Array(idx),
      bricks: bricks.size
    };
  }

  /* ---------- skin weights + material attributes ---------- */

  /**
   * For each vertex, primitives "own" the surface according to a softmax of
   * their distance. Bone weights and material channels are blended by
   * ownership, so they follow the same smooth transitions as the geometry.
   */
  function bindAttributes(positions, prims, boneIndex, matKeys) {
    const nv = positions.length / 3;
    const skinIndex = new Uint16Array(nv * 4);
    const skinWeight = new Float32Array(nv * 4);
    const nm = matKeys.length;
    const mats = new Float32Array(nv * nm);
    const adds = prims.filter(p => p.op === 'add');
    const resolved = adds.map(p => {
      const toArr = bw => bw ? Object.keys(bw).map(n => {
        if (!(n in boneIndex)) throw new Error('unknown bone ' + n);
        return [boneIndex[n], bw[n]];
      }) : [];
      const m = new Float32Array(nm);
      for (let i = 0; i < nm; i++) {
        const key = matKeys[i];
        m[i] = p.mat && key.name in p.mat ? p.mat[key.name] : key.def;
      }
      return { A: toArr(p.bones), B: p.bonesB ? toArr(p.bonesB) : null, m };
    });
    const nb = Object.keys(boneIndex).length;
    const bw = new Float64Array(nb);
    const dists = new Float64Array(adds.length);
    const svals = new Float64Array(adds.length);
    for (let v = 0; v < nv; v++) {
      const x = positions[v * 3], y = positions[v * 3 + 1], z = positions[v * 3 + 2];
      let dmin = 1e9;
      for (let i = 0; i < adds.length; i++) {
        const p = adds[i];
        const dx = x - p.bc[0], dy = y - p.bc[1], dz = z - p.bc[2];
        if (Math.sqrt(dx * dx + dy * dy + dz * dz) - p.br > 0.35) { dists[i] = 1e9; continue; }
        const d = evalPrim(p, x, y, z);
        dists[i] = d; svals[i] = lastS;
        if (d < dmin) dmin = d;
      }
      bw.fill(0);
      let wsum = 0;
      const mv = new Float64Array(nm);
      for (let i = 0; i < adds.length; i++) {
        if (dists[i] > 1e8) continue;
        const sig = 0.3 * adds[i].k + 0.008;
        const w = Math.exp(-(dists[i] - dmin) / sig);
        if (w < 1e-4) continue;
        wsum += w;
        const r = resolved[i];
        if (r.B) {
          const s = svals[i];
          for (const [b, ww] of r.A) bw[b] += w * ww * (1 - s);
          for (const [b, ww] of r.B) bw[b] += w * ww * s;
        } else {
          for (const [b, ww] of r.A) bw[b] += w * ww;
        }
        for (let c = 0; c < nm; c++) mv[c] += w * r.m[c];
      }
      for (let c = 0; c < nm; c++) mats[v * nm + c] = wsum > 0 ? mv[c] / wsum : matKeys[c].def;
      // top 4 bones
      const top = [];
      for (let b = 0; b < nb; b++) {
        if (bw[b] <= 0) continue;
        top.push([b, bw[b]]);
      }
      top.sort((a, b) => b[1] - a[1]);
      let tsum = 0;
      for (let t = 0; t < 4 && t < top.length; t++) tsum += top[t][1];
      for (let t = 0; t < 4; t++) {
        if (t < top.length && tsum > 0) {
          skinIndex[v * 4 + t] = top[t][0];
          skinWeight[v * 4 + t] = top[t][1] / tsum;
        }
      }
    }
    return { skinIndex, skinWeight, mats };
  }

  /** Laplacian smoothing of skin weights over mesh connectivity. */
  function smoothWeights(nv, indices, skinIndex, skinWeight, nBones, iterations) {
    const adj = Array.from({ length: nv }, () => []);
    for (let i = 0; i < indices.length; i += 3) {
      const a = indices[i], b = indices[i + 1], c = indices[i + 2];
      adj[a].push(b, c); adj[b].push(a, c); adj[c].push(a, b);
    }
    // dense-ish per-vertex maps
    let cur = new Array(nv);
    for (let v = 0; v < nv; v++) {
      const m = new Map();
      for (let t = 0; t < 4; t++) {
        const w = skinWeight[v * 4 + t];
        if (w > 0) m.set(skinIndex[v * 4 + t], w);
      }
      cur[v] = m;
    }
    for (let it = 0; it < iterations; it++) {
      const next = new Array(nv);
      for (let v = 0; v < nv; v++) {
        const m = new Map(cur[v]);
        for (const [b, w] of m) m.set(b, w * 0.5);
        const nbrs = adj[v];
        const f = nbrs.length ? 0.5 / nbrs.length : 0;
        for (const u of nbrs) for (const [b, w] of cur[u]) m.set(b, (m.get(b) || 0) + w * f);
        next[v] = m;
      }
      cur = next;
    }
    for (let v = 0; v < nv; v++) {
      const top = [...cur[v].entries()].sort((a, b) => b[1] - a[1]).slice(0, 4);
      const s = top.reduce((a, e) => a + e[1], 0) || 1;
      for (let t = 0; t < 4; t++) {
        skinIndex[v * 4 + t] = t < top.length ? top[t][0] : 0;
        skinWeight[v * 4 + t] = t < top.length ? top[t][1] / s : 0;
      }
    }
  }

  G.SDF = { ellipsoid, capsule, evalList, evalPrim, polygonize, bindAttributes, smoothWeights, smin, smax };
})(window.GIRAFFE = window.GIRAFFE || {});
