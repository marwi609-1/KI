/*
 * Assembles the giraffe: skeleton, sculpted skinned mesh, eyes and ears.
 */
(function (G) {
  'use strict';

  function bakeAO(positions, normals, prims) {
    const nv = positions.length / 3;
    const ao = new Float32Array(nv);
    const adds = prims;
    const dists = [0.035, 0.08, 0.14, 0.22, 0.32];
    const wts = [1.0, 0.85, 0.7, 0.55, 0.4];
    const wsum = wts.reduce((a, b) => a + b, 0);
    for (let v = 0; v < nv; v++) {
      const x = positions[v * 3], y = positions[v * 3 + 1], z = positions[v * 3 + 2];
      const list = [];
      for (const p of adds) {
        const dx = x - p.bc[0], dy = y - p.bc[1], dz = z - p.bc[2];
        if (Math.sqrt(dx * dx + dy * dy + dz * dz) - p.br < 0.45 + p.k) list.push(p);
      }
      let occ = 0;
      for (let i = 0; i < dists.length; i++) {
        const hh = dists[i];
        const d = G.SDF.evalList(list,
          x + normals[v * 3] * hh, y + normals[v * 3 + 1] * hh, z + normals[v * 3 + 2] * hh);
        occ += wts[i] * Math.max(0, hh - d) / hh;
      }
      occ /= wsum;
      // ground occlusion near the hooves
      const g = Math.exp(-y / 0.12) * 0.35;
      ao[v] = Math.max(0.2, Math.min(1, 1 - 1.5 * occ - g));
    }
    return ao;
  }

  function earGeometry() {
    const L = 0.2, W = 0.046, D = 0.024, nu = 18, nv = 10;
    const pos = [], uv = [], idx = [];
    for (let i = 0; i <= nu; i++) {
      const u = i / nu;
      const w = W * Math.pow(Math.sin(Math.PI * Math.pow(0.16 + 0.84 * u, 0.92)), 0.72);
      for (let j = 0; j <= nv; j++) {
        const v = j / nv * 2 - 1;
        const cup = D * (1 - v * v) * (0.35 + 0.65 * Math.sin(Math.PI * Math.min(1, u * 1.1)));
        const droop = -0.035 * u * u;
        pos.push(u * L, v * w + droop, -cup);
        uv.push(u, j / nv);
      }
    }
    for (let i = 0; i < nu; i++)
      for (let j = 0; j < nv; j++) {
        const a = i * (nv + 1) + j, b = a + nv + 1;
        idx.push(a, b, b + 1, a, b + 1, a + 1);
      }
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.Float32BufferAttribute(pos, 3));
    g.setAttribute('uv', new THREE.Float32BufferAttribute(uv, 2));
    g.setIndex(idx);
    g.computeVertexNormals();
    return g;
  }

  function basisQuat(x, zHint) {
    const X = new THREE.Vector3().fromArray(x).normalize();
    const Z = new THREE.Vector3().fromArray(zHint);
    Z.addScaledVector(X, -Z.dot(X)).normalize();
    const Y = new THREE.Vector3().crossVectors(Z, X);
    const m = new THREE.Matrix4().makeBasis(X, Y, Z);
    return new THREE.Quaternion().setFromRotationMatrix(m);
  }

  function createGiraffe(opts) {
    opts = opts || {};
    const h = opts.resolution || 0.016;
    const A = G.Anatomy.build();

    // ---------- skeleton ----------
    const bones = {}, boneIndex = {}, list = [], rest = {};
    for (const b of A.bones) {
      const bone = new THREE.Bone();
      bone.name = b.name;
      const parentDef = b.parent ? A.bones.find(x => x.name === b.parent) : null;
      const ph = parentDef ? parentDef.head : [0, 0, 0];
      bone.position.set(b.head[0] - ph[0], b.head[1] - ph[1], b.head[2] - ph[2]);
      if (b.parent) bones[b.parent].add(bone);
      bones[b.name] = bone;
      boneIndex[b.name] = list.length;
      list.push(bone);
      rest[b.name] = {
        head: new THREE.Vector3().fromArray(b.head),
        tail: new THREE.Vector3().fromArray(b.tail),
        parent: b.parent
      };
    }
    const root = bones.root;
    root.updateMatrixWorld(true);
    const skeleton = new THREE.Skeleton(list);

    // ---------- mesh ----------
    const t0 = performance.now();
    const surf = G.SDF.polygonize(A.prims, h);
    const t1 = performance.now();
    const at = G.SDF.bindAttributes(surf.positions, A.prims, boneIndex, G.Anatomy.MAT_KEYS);
    G.SDF.smoothWeights(surf.positions.length / 3, surf.indices, at.skinIndex, at.skinWeight, list.length, 3);
    const ao = bakeAO(surf.positions, surf.normals, A.prims.filter(p => p.op === 'add'));
    const t2 = performance.now();

    const nv = surf.positions.length / 3;
    const matA = new Float32Array(nv * 4), matB = new Float32Array(nv * 4);
    const nm = G.Anatomy.MAT_KEYS.length;
    for (let v = 0; v < nv; v++) {
      for (let c = 0; c < 4; c++) {
        matA[v * 4 + c] = at.mats[v * nm + c];
        matB[v * 4 + c] = at.mats[v * nm + 4 + c];
      }
      matB[v * 4 + 2] = ao[v];
    }

    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.BufferAttribute(surf.positions, 3));
    geo.setAttribute('normal', new THREE.BufferAttribute(surf.normals, 3));
    geo.setAttribute('skinIndex', new THREE.Uint16BufferAttribute(at.skinIndex, 4));
    geo.setAttribute('skinWeight', new THREE.Float32BufferAttribute(at.skinWeight, 4));
    geo.setAttribute('aMatA', new THREE.Float32BufferAttribute(matA, 4));
    geo.setAttribute('aMatB', new THREE.Float32BufferAttribute(matB, 4));
    geo.setIndex(new THREE.BufferAttribute(surf.indices, 1));

    const headFrame = {
      origin: new THREE.Vector3().fromArray(A.head.atlas),
      dir: new THREE.Vector3().fromArray(A.head.dir),
      up: new THREE.Vector3().fromArray(A.head.up)
    };
    const material = G.Material.createCoatMaterial(headFrame);
    const mesh = new THREE.SkinnedMesh(geo, material);
    mesh.bind(skeleton, new THREE.Matrix4());
    mesh.frustumCulled = false;
    mesh.castShadow = true;
    mesh.receiveShadow = true;

    // ---------- eyes & ears (rigid, parented to the head bone) ----------
    const headBone = bones.head;
    const atlas = rest.head.head;
    const toHead = p => new THREE.Vector3().fromArray(p).sub(atlas);
    const eyeMat = new THREE.MeshPhysicalMaterial({
      color: 0x080504, roughness: 0.12, clearcoat: 1, clearcoatRoughness: 0.04
    });
    const eyeGeo = new THREE.SphereGeometry(0.032, 24, 16);
    const lidMat = new THREE.MeshStandardMaterial({ color: 0x150e0a, roughness: 0.75 });
    const ears = [];
    const earMat = G.Material.createEarMaterial();
    const earGeo = earGeometry();
    const HD = A.head.dir, HN = A.head.up;
    const eyelids = [];
    const lidCapGeo = new THREE.SphereGeometry(0.0345, 24, 10, 0, Math.PI * 2, 0, Math.PI * 0.5);
    const lidSkinMat = new THREE.MeshStandardMaterial({ color: 0x3b2516, roughness: 0.8 });
    const lashGeo = new THREE.CylinderGeometry(0.0007, 0.0016, 0.034, 4, 1);
    lashGeo.translate(0, 0.017, 0);
    for (const s of [1, -1]) {
      const eye = new THREE.Mesh(eyeGeo, eyeMat);
      const eyeC = toHead(A.head.local(0.15, 0.032, s * 0.103));
      eye.position.copy(eyeC);
      eye.castShadow = true;
      headBone.add(eye);
      // eyelid rim + upper lashes
      const out = new THREE.Vector3(0.25 * HD[0], 0.25 * HD[1], s).normalize();
      const lidQ = basisQuat(HD, out.toArray());
      const lid = new THREE.Mesh(new THREE.TorusGeometry(0.029, 0.0075, 8, 28), lidMat);
      lid.position.copy(eyeC).addScaledVector(out, 0.004);
      lid.quaternion.copy(lidQ);
      lid.scale.set(1.12, 0.92, 1);
      headBone.add(lid);
      // upper eyelid: a skin cap that rotates down over the eye to blink
      const lidPivot = new THREE.Object3D();
      lidPivot.position.copy(eyeC);
      lidPivot.quaternion.copy(lidQ);
      const cap = new THREE.Mesh(lidCapGeo, lidSkinMat);
      lidPivot.add(cap);
      headBone.add(lidPivot);
      eyelids.push(cap);
      for (let i = 0; i < 11; i++) {
        const a = Math.PI * (0.12 + 0.76 * i / 10);       // along the upper lid
        const lash = new THREE.Mesh(lashGeo, lidMat);
        const local = new THREE.Vector3(Math.cos(a) * 0.033, Math.sin(a) * 0.03, 0.006);
        lash.position.copy(local.applyQuaternion(lidQ)).add(lid.position);
        // radiate outward from the lid, tilted away from the eye
        const dir = new THREE.Vector3(Math.cos(a) * 0.8, Math.sin(a) * 0.8, 0.75).normalize().applyQuaternion(lidQ);
        lash.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), dir);
        headBone.add(lash);
      }

      const pivot = new THREE.Object3D();
      pivot.position.copy(toHead(A.head.local(0.005, 0.10, s * 0.085)));
      const earDir = [
        -0.55 * HD[0] - 0.05 * HN[0], -0.55 * HD[1] - 0.05 * HN[1], s * 0.85
      ];
      const cupFace = [0.8 * HD[0] + 0.3 * HN[0], 0.8 * HD[1] + 0.3 * HN[1], s * 0.5];
      pivot.quaternion.copy(basisQuat(earDir, cupFace));
      const ear = new THREE.Mesh(earGeo, earMat);
      ear.castShadow = true;
      pivot.add(ear);
      headBone.add(pivot);
      ears.push({ pivot, base: pivot.quaternion.clone(), side: s });
    }

    return {
      anatomy: A, root, bones, rest, skeleton, mesh, ears, eyelids, headFrame,
      stats: { verts: nv, tris: surf.indices.length / 3, meshMs: t1 - t0, bindMs: t2 - t1 }
    };
  }

  G.createGiraffe = createGiraffe;
})(window.GIRAFFE = window.GIRAFFE || {});
