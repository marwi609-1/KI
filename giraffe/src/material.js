/*
 * Giraffe coat: procedural reticulated pattern evaluated in rest-pose space,
 * so it sticks to the skin while the skeleton deforms the mesh.
 */
(function (G) {
  'use strict';

  const NOISE_GLSL = /* glsl */`
    vec3 g_hash33(vec3 p) {
      p = fract(p * vec3(0.1031, 0.1030, 0.0973));
      p += dot(p, p.yxz + 33.33);
      return fract((p.xxy + p.yxx) * p.zyx);
    }
    float g_hash13(vec3 p) {
      p = fract(p * 0.1031);
      p += dot(p, p.zyx + 31.32);
      return fract((p.x + p.y) * p.z);
    }
    float g_noise(vec3 p) {
      vec3 i = floor(p); vec3 f = fract(p);
      f = f * f * (3.0 - 2.0 * f);
      return mix(mix(mix(g_hash13(i), g_hash13(i + vec3(1,0,0)), f.x),
                     mix(g_hash13(i + vec3(0,1,0)), g_hash13(i + vec3(1,1,0)), f.x), f.y),
                 mix(mix(g_hash13(i + vec3(0,0,1)), g_hash13(i + vec3(1,0,1)), f.x),
                     mix(g_hash13(i + vec3(0,1,1)), g_hash13(i + vec3(1,1,1)), f.x), f.y), f.z);
    }
    float g_fbm(vec3 p) {
      float a = 0.5, s = 0.0;
      for (int i = 0; i < 4; i++) { s += a * g_noise(p); p = p * 2.03 + 17.1; a *= 0.5; }
      return s;
    }
  `;

  const COAT_GLSL = /* glsl */`
    ${NOISE_GLSL}
    // Voronoi with exact distance to the cell border (two-pass)
    vec3 g_cells(vec3 x) {
      vec3 n = floor(x); vec3 f = fract(x);
      vec3 mg = vec3(0.0), mr = vec3(0.0); float md = 8.0;
      for (int k = -1; k <= 1; k++) for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
        vec3 g = vec3(float(i), float(j), float(k));
        vec3 r = g + g_hash33(n + g) * 0.9 + 0.05 - f;
        float d = dot(r, r);
        if (d < md) { md = d; mr = r; mg = g; }
      }
      float bd = 8.0;
      for (int k = -1; k <= 1; k++) for (int j = -1; j <= 1; j++) for (int i = -1; i <= 1; i++) {
        vec3 g = mg + vec3(float(i), float(j), float(k));
        vec3 r = g + g_hash33(n + g) * 0.9 + 0.05 - f;
        vec3 dr = r - mr;
        if (dot(dr, dr) > 1e-5) bd = min(bd, dot(0.5 * (mr + r), normalize(dr)));
      }
      return vec3(bd, g_hash13(n + mg), sqrt(md));
    }

    uniform vec3 uHeadOrigin;
    uniform vec3 uHeadDir;
    uniform vec3 uHeadUp;

    // derivative-based bump (no tangents needed)
    vec3 g_bump(vec3 surfPos, vec3 n, float h) {
      vec3 sx = dFdx(surfPos), sy = dFdy(surfPos);
      vec3 r1 = cross(sy, n), r2 = cross(n, sx);
      float det = dot(sx, r1) * (gl_FrontFacing ? 1.0 : -1.0);
      vec3 grad = sign(det) * (dFdx(h) * r1 + dFdy(h) * r2);
      return normalize(abs(det) * n - grad);
    }

    vec3 giraffeCoat(vec3 p, vec3 n, vec4 mA, vec4 mB, out float rough) {
      float hoof = mA.x, hair = mA.y, mane = mA.z, nose = mA.w;
      float fs = mB.x, patAmt = clamp(mB.y, 0.0, 1.0);

      // ---- reticulated patches ----
      // Pattern frequency varies over the body (fine on face/legs, coarse on
      // the trunk). Scaling p directly would shear the cells wherever the
      // frequency changes, so evaluate two fixed frequency levels and morph.
      float cellSize = 0.28;
      vec3 w = vec3(g_fbm(p * 5.0), g_fbm(p * 5.0 + 7.3), g_fbm(p * 5.0 + 3.1)) - 0.5;
      vec3 jit = (vec3(g_noise(p * 31.0), g_noise(p * 31.0 + 4.7), g_noise(p * 31.0 + 9.2)) - 0.5) * 0.10;
      float lv = clamp(log(max(fs, 1.0)) / log(1.55), 0.0, 3.999);
      float l0 = floor(lv), lt = smoothstep(0.15, 0.85, lv - l0);
      float f0 = pow(1.55, l0), f1 = f0 * 1.55;
      vec3 v0 = g_cells(p * f0 / cellSize + w * 0.75 + jit + l0 * 13.7);
      vec3 v1 = g_cells(p * f1 / cellSize + w * 0.75 + jit + (l0 + 1.0) * 13.7);
      vec3 v = mix(v0, v1, lt);
      float lineW = 0.052 + 0.03 * (g_fbm(p * 9.0 + 2.0) - 0.5);
      float aa = max(fwidth(v.x), 1e-4);
      float inPatch = smoothstep(lineW - aa, lineW + aa, v.x);
      vec3 liver = vec3(0.14, 0.042, 0.013);
      vec3 chestnut = vec3(0.31, 0.105, 0.032);
      vec3 pc = mix(liver, chestnut, 0.25 + 0.6 * v.y);
      pc *= mix(1.08, 0.86, smoothstep(0.05, 0.45, v.x));       // slightly darker cores
      pc *= 0.9 + 0.2 * g_fbm(p * 14.0);

      // cream reticulation, warmer on the body, whiter on the legs
      vec3 cream = mix(vec3(0.66, 0.53, 0.35), vec3(0.62, 0.53, 0.40), smoothstep(1.6, 0.6, p.y));
      cream = mix(cream, vec3(0.55, 0.47, 0.38), smoothstep(0.45, 0.05, p.y));   // dusty fetlocks
      cream *= 0.93 + 0.1 * g_fbm(p * 11.0);

      // fade pattern on lower legs and the underside of the trunk
      float legFade = smoothstep(0.25, 1.2, p.y);
      float belly = smoothstep(1.6, 2.2, p.y) * smoothstep(-0.45, -0.85, n.y);
      float amt = patAmt * mix(0.0, 1.0, legFade) * (1.0 - 0.75 * belly);
      // as the pattern fades, patches shrink and lighten (the line widens)
      float shrink = smoothstep(lineW - aa + (1.0 - amt) * 0.35, lineW + aa + (1.0 - amt) * 0.35, v.x);
      vec3 coat = mix(cream, mix(pc, mix(pc, cream, 0.35), 1.0 - amt), shrink * smoothstep(0.0, 0.25, amt));

      // ---- head details ----
      vec3 hp = p - uHeadOrigin;
      float hu = dot(hp, uHeadDir), hv = dot(hp, uHeadUp);
      vec3 hl = cross(uHeadDir, uHeadUp);
      float hw = dot(hp, hl);
      float onHead = smoothstep(-0.12, -0.02, hu) * step(length(hp), 0.9);
      // pale muzzle and cheeks, dark eye patches
      coat = mix(coat, vec3(0.36, 0.24, 0.14), onHead * smoothstep(0.30, 0.50, hu) * 0.75);
      coat = mix(coat, vec3(0.24, 0.16, 0.10), onHead * smoothstep(0.52, 0.66, hu) * 0.6);
      // nostrils: two slits on top of the muzzle
      float nsl = length(vec2((hu - 0.555) * 2.2, (abs(hw) - 0.035) * 6.0 + (hu - 0.555) * 2.0));
      float nostril = onHead * (1.0 - smoothstep(0.035, 0.06, nsl)) * step(-0.04, hv);
      // mouth line
      float mouth = onHead * smoothstep(0.52, 0.58, hu) * (1.0 - smoothstep(0.003, 0.010, abs(hv + 0.112 + 0.05 * (hu - 0.6))));

      // ---- hair, mane, hooves, bare skin ----
      vec3 skinDark = vec3(0.10, 0.075, 0.065);
      coat = mix(coat, skinDark * (0.8 + 0.4 * g_noise(p * 60.0)), clamp(nose, 0.0, 1.0));
      coat = mix(coat, skinDark * 0.6, clamp(nostril + mouth * 0.9, 0.0, 1.0));

      float strands = g_noise(vec3(p.x * 140.0, p.y * 10.0, p.z * 140.0));
      float bristle = g_noise(vec3(p.x * 220.0 + p.y * 150.0, p.y * 25.0 - p.x * 18.0, p.z * 260.0));
      vec3 maneCol = mix(vec3(0.05, 0.022, 0.01), vec3(0.20, 0.09, 0.035), bristle * bristle);
      coat = mix(coat, maneCol, smoothstep(0.25, 0.85, mane));
      vec3 hairCol = vec3(0.025, 0.02, 0.018) * (0.6 + 0.8 * strands);
      coat = mix(coat, hairCol, smoothstep(0.15, 0.7, hair));
      vec3 hoofCol = vec3(0.075, 0.068, 0.062) * (0.8 + 0.35 * g_noise(vec3(p.x * 40.0, p.y * 300.0, p.z * 40.0)));
      float hoofM = smoothstep(0.35, 0.65, hoof);
      coat = mix(coat, hoofCol, hoofM);

      // fine hair texture
      float fur = g_noise(vec3(p.x * 220.0, p.y * 70.0, p.z * 220.0));
      coat *= mix(1.0, 0.9 + 0.18 * fur, 1.0 - hoofM);

      rough = mix(0.78, 0.42, hoofM);
      rough = mix(rough, 0.55, clamp(nose, 0.0, 1.0));
      rough = mix(rough, 0.9, smoothstep(0.15, 0.7, hair + mane));
      return coat;
    }
  `;

  function createCoatMaterial(headFrame) {
    const mat = new THREE.MeshPhysicalMaterial({
      color: 0xffffff,
      roughness: 0.8,
      metalness: 0.0,
      sheen: 0.35,
      sheenRoughness: 0.55,
      sheenColor: new THREE.Color(0.6, 0.5, 0.38)
    });
    mat.onBeforeCompile = (shader) => {
      shader.uniforms.uHeadOrigin = { value: headFrame.origin };
      shader.uniforms.uHeadDir = { value: headFrame.dir };
      shader.uniforms.uHeadUp = { value: headFrame.up };
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>', `#include <common>
          attribute vec4 aMatA; attribute vec4 aMatB;
          varying vec3 vRest; varying vec3 vRestN; varying vec4 vMatA; varying vec4 vMatB;`)
        .replace('#include <begin_vertex>', `#include <begin_vertex>
          vRest = position; vRestN = normal; vMatA = aMatA; vMatB = aMatB;`);
      shader.fragmentShader = shader.fragmentShader
        .replace('#include <common>', `#include <common>
          varying vec3 vRest; varying vec3 vRestN; varying vec4 vMatA; varying vec4 vMatB;
          ${COAT_GLSL}
          float g_rough = 0.8;`)
        .replace('#include <color_fragment>', `#include <color_fragment>
          diffuseColor.rgb = giraffeCoat(vRest, normalize(vRestN), vMatA, vMatB, g_rough);`)
        .replace('#include <roughnessmap_fragment>', `#include <roughnessmap_fragment>
          roughnessFactor = g_rough;`)
        .replace('#include <normal_fragment_maps>', `#include <normal_fragment_maps>
          {
            // short hair: fine streaks along the (mostly downward) hair flow, faded with distance
            float px = length(fwidth(vRest));
            float fade = 1.0 - smoothstep(0.002, 0.008, px);
            float hh = g_noise(vec3(vRest.x * 260.0, vRest.y * 70.0, vRest.z * 260.0)) * 0.0007
                     + g_noise(vRest * 45.0) * 0.0012;
            normal = g_bump(-vViewPosition, normal, hh * fade);
          }`)
        .replace('#include <aomap_fragment>', `#include <aomap_fragment>
          float g_ao = clamp(vMatB.z, 0.0, 1.0);
          reflectedLight.indirectDiffuse *= g_ao;
          reflectedLight.indirectSpecular *= g_ao;
          #if defined( USE_SHEEN )
            sheenSpecularIndirect *= g_ao;
          #endif`);
    };
    mat.customProgramCacheKey = () => 'giraffe-coat-v1';
    return mat;
  }

  /** Ear material: patterned outside, pale hairy inside, dark tip. */
  function createEarMaterial() {
    const mat = new THREE.MeshStandardMaterial({ color: 0xffffff, roughness: 0.85, side: THREE.DoubleSide });
    mat.onBeforeCompile = (shader) => {
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>', '#include <common>\nvarying vec2 vEarUv;')
        .replace('#include <begin_vertex>', '#include <begin_vertex>\nvEarUv = uv;');
      shader.fragmentShader = shader.fragmentShader
        .replace('#include <common>', `#include <common>
          varying vec2 vEarUv;
          ${NOISE_GLSL}`)
        .replace('#include <color_fragment>', `#include <color_fragment>
          float u = vEarUv.x, vv = vEarUv.y;
          float hairN = g_noise(vec3(u * 60.0, vv * 6.0, 1.0));
          vec3 outer = mix(vec3(0.36, 0.20, 0.09), vec3(0.16, 0.07, 0.03), smoothstep(0.6, 0.98, u));
          outer *= 0.85 + 0.3 * g_noise(vec3(u * 25.0, vv * 25.0, 3.0));
          vec3 inner = mix(vec3(0.42, 0.32, 0.22), vec3(0.22, 0.13, 0.07), smoothstep(0.45, 0.95, abs(vv - 0.5) * 2.0));
          inner *= 0.8 + 0.3 * hairN;
          inner = mix(inner, vec3(0.16, 0.09, 0.05), smoothstep(0.8, 1.0, u) * 0.7);
          diffuseColor.rgb = gl_FrontFacing ? inner : outer;`);
    };
    mat.customProgramCacheKey = () => 'giraffe-ear-v1';
    return mat;
  }

  G.Material = { createCoatMaterial, createEarMaterial, NOISE_GLSL };
})(window.GIRAFFE = window.GIRAFFE || {});
