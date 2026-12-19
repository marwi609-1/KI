// =====================================================================
//  OSTRAKON scene kernel – shared between the CPU path (compiled as C++
//  through glsl.h) and the GPU path (Vulkan compute, render.comp).
//  Units: kilometres, seconds. Station centre at origin, axis +Y points
//  at the planet. Only a GLSL/C++ common subset is used here:
//  no swizzles, no array initialisers, out-params via INOUT()/OUT().
// =====================================================================

KCONST float PI = 3.14159265;
KCONST float TAU = 6.2831853;
KCONST float SR = 80.0;          // station radius
KCONST float TR_HW = 0.40;       // equatorial trench half width
KCONST float TR_D = 1.20;        // trench depth
KCONST float CAPH = 1.75;        // max hull relief above SR (ribs + greebles)
KCONST float BOUND_R = 96.0;     // bounding sphere incl. crown
KCONST float PR = 2800.0;        // planet radius
KCONST float PLY = 12000.0;      // planet centre on +Y

// ------------------------------------------------------------------ hashing
uint hashu(uint x) {
    x ^= x >> 16; x *= 0x7feb352du;
    x ^= x >> 15; x *= 0x846ca68bu;
    x ^= x >> 16;
    return x;
}
uint hash3i(int a, int b, int c) {
    return hashu(uint(a) * 0x8da6b343u ^ hashu(uint(b) * 0xd8163841u ^ hashu(uint(c) + 0x9e3779b9u)));
}
float u01(uint h) { return float(h >> 8) * (1.0 / 16777216.0); }

float vnoise(vec3 p) {
    vec3 i = floor(p);
    vec3 f = p - i;
    vec3 w = f * f * (3.0 - 2.0 * f);
    int ix = int(i.x); int iy = int(i.y); int iz = int(i.z);
    float a = u01(hash3i(ix, iy, iz));
    float b = u01(hash3i(ix + 1, iy, iz));
    float c = u01(hash3i(ix, iy + 1, iz));
    float d = u01(hash3i(ix + 1, iy + 1, iz));
    float e = u01(hash3i(ix, iy, iz + 1));
    float f2 = u01(hash3i(ix + 1, iy, iz + 1));
    float g = u01(hash3i(ix, iy + 1, iz + 1));
    float h = u01(hash3i(ix + 1, iy + 1, iz + 1));
    float x0 = mix(mix(a, b, w.x), mix(c, d, w.x), w.y);
    float x1 = mix(mix(e, f2, w.x), mix(g, h, w.x), w.y);
    return mix(x0, x1, w.z);
}
float fbm(vec3 p, int oct) {
    float s = 0.0; float a = 0.5;
    for (int i = 0; i < oct; i++) { s += a * vnoise(p); p = p * 2.03 + vec3(1.7, 9.2, 3.1); a *= 0.5; }
    return s;
}

float sdBox2(vec2 q, vec2 e) {
    vec2 d = abs(q) - e;
    return length(max(d, 0.0)) + min(max(d.x, d.y), 0.0);
}
float sdBox3(vec3 q, vec3 e) {
    vec3 d = abs(q) - e;
    return length(max(d, 0.0)) + min(max(d.x, max(d.y, d.z)), 0.0);
}
float sdRoundCone(vec3 p, vec3 a, vec3 b, float r1, float r2) {
    vec3 ba = b - a; float l2 = dot(ba, ba); float rr = r1 - r2;
    float a2 = l2 - rr * rr; float il2 = 1.0 / l2;
    vec3 pa = p - a; float y = dot(pa, ba); float z = y - l2;
    vec3 xv = pa * l2 - ba * y; float x2 = dot(xv, xv);
    float y2 = y * y * l2; float z2 = z * z * l2;
    float k = sign(rr) * rr * rr * x2;
    if (sign(z) * a2 * z2 > k) return sqrt(x2 + z2) * il2 - r2;
    if (sign(y) * a2 * y2 < k) return sqrt(x2 + y2) * il2 - r1;
    return (sqrt(x2 * a2 * il2) + y * rr) * il2 - r1;
}

// per-ray flag: does this ray come near any hero ship? (thread-local on the CPU)
KGLOBAL float gShipRay = 1.0;

// ------------------------------------------------------------------ info
struct SInfo {
    float mat;     // 0 hull, 1 trench wall, 2 trench floor, 3 crown, 4 ship, 5 bridge, 6 bore
    float hv;      // random value of owning cell
    float scale;   // size of owning feature [km]
    float aux;     // ship class / misc
};

// ------------------------------------------------------------------ districts
// Rows of constant latitude, 13 km high and centred on the equator (the trench
// runs through the middle of a row), split into nearly square cells. Each cell
// is one district: 0 mixed, 1 habitat, 2 industry, 3 defence, 4 docks.
// Between districts runs a service corridor (half width DIST_CW) with a trunk
// line of pipes; type-specific geometry is cut away inside the corridor, so the
// SDF stays continuous where the district type changes.
// border: distance to the nearest district edge, along: coordinate along it
KCONST float DIST_S = 13.0;
KCONST float DIST_CW = 0.42;
int districtAt(float lon, float arcZ, float cl, OUT(float) border, OUT(float) along) {
    float row = floor((arcZ + 0.5 * DIST_S) / DIST_S);
    float zc = row * DIST_S;
    float clc = max(cos(zc / SR), 0.02);
    float circ = TAU * SR * clc;
    float n = max(floor(circ / DIST_S), 1.0);
    float cw = circ / n;
    float lonN = (lon / TAU + 0.5) * n;
    float col = floor(lonN);
    float lx = (lonN - col - 0.5) * cw * (cl / clc);
    float lz = arcZ - zc;
    float bx = 0.5 * cw * (cl / clc) - abs(lx);
    float bz = 0.5 * DIST_S - abs(lz);
    if (bx < bz) { border = bx; along = arcZ; }
    else { border = bz; along = lon * SR * cl; }
    int ci = int(mod(col, n));
    // art direction along the camera path: the landing district around the
    // trench is industry, the trench exit leads into docks
    if (int(row) == 0 && ci == 19) return 2;
    if (int(row) == 0 && ci == 20) return 4;
    float r = u01(hash3i(int(row), ci, 501));
    return r < 0.26 ? 0 : (r < 0.5 ? 1 : (r < 0.7 ? 2 : (r < 0.85 ? 3 : 4)));
}

// ------------------------------------------------------------------ hull greebles
// Ring tiling: rows of constant latitude, each row split into nearly square
// cells. Each octave adds features that stack on the plateau of the coarser
// octave. Octaves fade in continuously with the pixel footprint fp, so
// geometry grows out of the surface instead of popping.
// Octaves 0..4 carry the district vocabulary:
//   habitat  long terraces with window slots (near the camera)
//   industry cooling-fin fields, tank pairs, chimneys
//   defence  low heavy blocks, domes with collars, antenna masts
//   docks    hangar halls with lit openings
// info.aux: 0 block, 1 pipe, 2 dome, 3 hangar interior, 4 fins, 5 chimney top,
//           6 mast tip, 7 habitat block, 8 chimney shaft
float hullGreebles(float lon, float arcZ, float cl, float y, float H0, float fp, float dens,
                   bool wantInfo, INOUT(SInfo) info) {
    float H = H0;
    float d = 1e9;
    float cav = 1e9;     // hangar interiors, subtracted at the end
    float excl = 1e9;    // footprints of domes, tanks, fins: nothing stacks on them
    float border; float along;
    int dt = districtAt(lon, arcZ, cl, border, along);
    float corr = DIST_CW - border;   // > 0 inside the service corridor
    // trunk line along the corridor centre: one main pipe, two side pipes, saddles
    float wp = smoothstep(fp * 2.5, fp * 8.0, 0.11);
    if (wp > 0.0 && border < 0.3) {
        float ra = 0.055 * wp; float rb = 0.032 * wp;
        float dp = length(vec2(border, y - ra)) - ra;
        dp = min(dp, length(vec2(border - 0.15, y - rb)) - rb);
        float sa = max(max(abs(mod(along, 0.5) - 0.25) - 0.012, border - 0.2), y - 0.085 * wp);
        dp = min(dp, sa);
        if (dp < d) { d = dp; if (wantInfo) { info.hv = 0.3; info.scale = 0.1; info.aux = 1.0; } }
    } else if (wp > 0.0) d = min(d, max(border - 0.2, y - 0.12));
    float s = 2.4;
    for (int k = 0; k < 11; k++) {
        float w = smoothstep(fp * 2.5, fp * 8.0, s);
        if (w <= 0.0) break;
        float row = floor(arcZ / s);
        float zc = (row + 0.5) * s;
        float latc = zc / SR;
        float clc = max(cos(latc), 0.02);
        float circ = TAU * SR * clc;
        float n = max(floor(circ / s), 1.0);
        float cw = circ / n;
        float lonN = (lon / TAU + 0.5) * n;
        float col = floor(lonN);
        float lx = (lonN - col - 0.5) * cw * (cl / clc);
        float lz = arcZ - zc;
        uint h = hash3i(int(row), int(col), k * 7 + 3);
        float r0 = u01(h);
        float Hprev = H;
        float exclIn = excl;   // footprints claimed by coarser octaves
        bool typed = k <= 4;
        int ty = typed ? dt : 0;
        float cut = typed ? corr : -1e9;
        float pres = mix(0.25, 0.92, dens) - (k < 2 ? 0.25 : 0.0);
        if (ty == 1) pres += 0.08;
        if (ty == 4 && k == 2) pres -= 0.15;
        if (r0 < pres) {
            uint h2 = hashu(h);
            float r1 = u01(h2);
            float r2 = u01(hashu(h2 + 1u));
            float r3 = u01(hashu(h2 + 2u));
            float r4 = u01(hashu(h2 + 3u));
            float ex = (0.18 + 0.27 * r1) * cw;
            float ez = (0.18 + 0.27 * r2) * s;
            if (ty == 1) ex = (0.3 + 0.17 * r1) * cw;
            float hk = s * (k < 2 ? (0.015 + 0.06 * r3 * r3) : (k < 3 ? (0.02 + 0.12 * r3 * r3) : (0.04 + 0.27 * r3 * r3))) * w;
            if (ty == 3) hk *= 0.6;
            int shape = 0;   // 0 box, 1 pipe, 2 dome, 3 fins, 4 tanks, 5 chimney, 6 mast, 7 hangar
            if (k >= 3 && r3 > 0.86 && ty != 3) shape = 1;
            if (ty == 3 && k == 1 && r4 < 0.22 && abs(zc) > TR_HW + 1.0) shape = 2;
            if (ty == 2 && (k == 2 || k == 3) && r4 < 0.4) shape = 3;
            if (ty == 2 && k == 2 && r4 >= 0.4 && r4 < 0.7) shape = 4;
            if (ty == 2 && k == 3 && r4 > 0.965) shape = 5;
            if (ty == 3 && k == 4 && r4 < 0.035 && fp < 0.03 * s) shape = 6;
            if (ty == 4 && ((k == 1 && r4 < 0.3) || (k == 2 && r4 < 0.35))) shape = 7;
            float dS = 1e9;      // this cell's feature
            float dhS = 1e9;     // footprint that later octaves stack on
            float topS = H;
            float auxS = ty == 1 ? 7.0 : 0.0;
            if (shape == 1) {
                // pipe bundle running along the row
                float rad = 0.07 * s * w + 1e-5;
                dS = length(vec2(lz - (r2 - 0.5) * 0.5 * s, y - (H + rad))) - rad;
                dS = max(dS, abs(lx) - ex * 1.9);
                auxS = 1.0;
            } else if (shape == 2) {
                // dome on a drum: exact spherical cap, anchored to the hull base
                // (not to the stacked plateau, which can step under its footprint)
                float R = min(0.5 * cw, 0.5 * s) * (0.3 + 0.25 * r1);
                float rr = length(vec2(lx, lz));
                float b = H0 + 0.19 * w;
                float hd = max(0.55 * R * w, 1e-3);
                float Rs = (R * R + hd * hd) / (2.0 * hd);
                float dsph = length(vec3(lx, y - (b + hd - Rs), lz)) - Rs;
                float drum = max(rr - R * 1.06, y - b);
                dS = min(max(dsph, b - y), drum);
                excl = min(excl, max(rr - R * 1.06, cut));
                auxS = 2.0;
            } else if (shape == 3) {
                // cooling-fin field: low plinth with plates across the row
                float dh = sdBox2(vec2(lx, lz), vec2(ex, ez));
                float P = s * 0.06;
                float wf = smoothstep(fp * 1.5, fp * 4.0, P * 0.35);
                float base = max(dh, y - (H + mix(0.6, 0.3, wf) * hk));
                float fin = abs(mod(lx, P) - 0.5 * P) - 0.17 * P;
                float fins = max(max(dh, fin), y - (H + hk));
                dS = wf > 0.0 ? min(base, fins) : base;
                excl = min(excl, max(dh, cut));
                auxS = 4.0;
            } else if (shape == 4) {
                // pair of storage tanks with domed caps
                float R = min(0.5 * ex, ez);
                float rr = length(vec2(abs(lx) - 0.5 * ex, lz));
                float ht = hk * 1.3 + 0.05 * s * w;
                float prof = H + ht * (0.8 + 0.2 * sqrt(max(1.0 - rr * rr / (R * R), 0.0)));
                dS = max(rr - R, y - prof) * 0.9;
                excl = min(excl, max(rr - R, cut));
            } else if (shape == 5) {
                // chimney on a small plinth
                float rr = length(vec2(lx, lz));
                float rc = 0.06 * s;
                float hc = 0.9 * s * w;
                float plinth = max(sdBox2(vec2(lx, lz), vec2(0.16 * s, 0.16 * s)), y - (H + 0.05 * s * w));
                float ch = max(rr - rc, y - (H + hc));
                ch = max(ch, -max(rr - rc * 0.7, (H + hc - 0.01 * s) - y));   // hollow top
                dS = min(plinth, ch);
                auxS = (y > H + hc - 0.04 * s && rr < rc * 1.1) ? 5.0 : (y > H + 0.05 * s * w + 0.002 ? 8.0 : 0.0);
                excl = min(excl, max(sdBox2(vec2(lx, lz), vec2(0.16 * s, 0.16 * s)), cut));
            } else if (shape == 6) {
                // antenna mast with a cross arm, red tip light
                float rm = 0.03 * s * smoothstep(fp * 1.0, fp * 3.0, 0.03 * s);
                float hm = 1.3 * s * w;
                float plinth = max(sdBox2(vec2(lx, lz), vec2(0.12 * s, 0.12 * s)), y - (H + 0.06 * s * w));
                float mast = max(length(vec2(lx, lz)) - rm, y - (H + hm));
                float arm = sdBox3(vec3(lx, y - (H + hm * 0.78), lz), vec3(rm * 0.6, rm * 0.6, 0.22 * s));
                dS = min(plinth, min(mast, arm));
                auxS = y > H + hm - 0.03 * s ? 6.0 : 0.0;
                excl = min(excl, max(sdBox2(vec2(lx, lz), vec2(0.12 * s, 0.12 * s)), cut));
            } else if (shape == 7) {
                // hangar hall: open towards +-lon, lit inside
                float exh = (0.3 + 0.12 * r1) * cw; float ezh = (0.3 + 0.12 * r2) * s;
                float hh = s * (0.12 + 0.08 * r3) * w;
                float dh = sdBox2(vec2(lx, lz), vec2(exh, ezh));
                dS = max(dh, y - (H + hh));
                dhS = max(dh, cut); topS = H + hh;
                float sg = r2 < 0.5 ? 1.0 : -1.0;
                float inner = sdBox3(vec3(lx - sg * 0.3 * exh, y - (H + 0.45 * hh), lz), vec3(0.8 * exh, 0.36 * hh, 0.78 * ezh));
                cav = min(cav, max(inner, cut));
            } else {
                float dh = sdBox2(vec2(lx, lz), vec2(ex, ez));
                float top = H + hk;
                dS = max(dh, y - top);
                dhS = max(dh, cut); topS = top;
                if (ty == 1 && (k == 2 || k == 3)) {
                    // window slots cut into the terrace faces, only near the camera
                    float wg = smoothstep(fp * 1.5, fp * 5.0, 0.0016);
                    if (wg > 0.0) {
                        float m = abs(mod(y - Hprev, 0.009) - 0.0045) - 0.0016;
                        float gr = max(max(-(dh + 0.003 * wg), m), max(y - (top - 0.004), Hprev + 0.004 - y));
                        dS = max(dS, -gr);
                    }
                }
            }
            dS = max(max(dS, cut), -exclIn);
            dhS = max(dhS, -exclIn);
            if (dS < d) { d = dS; if (wantInfo) { info.hv = r1; info.scale = s; info.aux = auxS; } }
            if (dhS < 0.0) H = topS;
        }
        // conservative bound for features of neighbouring cells. Relative
        // heights: generic blocks, then the tallest typed feature per octave
        // (domes 0.34, tanks 0.24, chimneys 0.95, masts 1.35). Cells of another
        // district are at least border + DIST_CW away (corridor cut).
        float bhG = k < 1 ? 0.08 : (k < 2 ? 0.08 : (k < 3 ? 0.15 : 0.32));
        float bhMax = k < 1 ? 0.08 : (k < 2 ? 0.34 : (k < 3 ? 0.24 : (k < 4 ? 0.95 : (k < 5 && fp < 0.03 * s ? 1.35 : 0.32))));
        float bhA = bhG;
        if (k == 1 && dt == 3) bhA = 0.34;
        if (k == 1 && dt == 4) bhA = 0.21;
        if (k == 2 && dt == 2) bhA = 0.24;
        if (k == 2 && dt == 4) bhA = 0.21;
        if (k == 3 && dt == 2) bhA = 0.95;
        if (k == 4 && dt == 3) bhA = bhMax;
        float edge = min(0.5 * cw - abs(lx), 0.5 * s - abs(lz));
        float edgeB = edge + max(0.05 * s, fp);
        float bnd = max(edgeB, y - (Hprev + bhA * s));
        if (bhA < bhMax) bnd = min(bnd, max(max(edgeB, y - (Hprev + bhMax * s)), border + DIST_CW));
        bnd = max(bnd, -exclIn);
        d = min(d, bnd);
        s *= 0.45;
    }
    if (cav < 1e8) {
        if (wantInfo && -cav > d - 1e-6) info.aux = 3.0;
        d = max(d, -cav);
    }
    return d;
}

// generic flat-grid greebles (trench walls and floor). uv on the surface,
// hgt = height above the base plane (positive = into free space).
float gridGreebles(vec2 uv, float hgt, float s0, int nOct, int seed, float fp, float dens,
                   float vmin, float vmax, bool wantInfo, INOUT(SInfo) info) {
    float H = 0.0;
    float d = 1e9;
    float s = s0;
    for (int k = 0; k < nOct; k++) {
        float w = smoothstep(fp * 2.5, fp * 8.0, s);
        if (w <= 0.0) break;
        float cx = floor(uv.x / s); float cy = floor(uv.y / s);
        float lx = uv.x - (cx + 0.5) * s; float ly = uv.y - (cy + 0.5) * s;
        uint h = hash3i(int(cx), int(cy), k * 13 + seed);
        float Hprev = H;
        float cyc = (cy + 0.5) * s;
        if (u01(h) < dens && cyc > vmin && cyc < vmax) {
            uint h2 = hashu(h);
            float r1 = u01(h2); float r2 = u01(hashu(h2 + 1u)); float r3 = u01(hashu(h2 + 2u));
            vec2 e = vec2((0.2 + 0.27 * r1) * s, (0.12 + 0.3 * r2) * s);
            if (k > 1 && r3 > 0.8) e = vec2(0.49 * s, 0.06 * s);   // long conduit
            float dh = sdBox2(vec2(lx, ly), e);
            float top = H + s * (0.05 + 0.3 * r3 * r3) * w;
            float db = max(dh, hgt - top);
            if (db < d) { d = db; if (wantInfo) { info.hv = r1; info.scale = s; } }
            if (dh < 0.0) H = top;
        }
        float edge = min(0.5 * s - abs(lx), 0.5 * s - abs(ly));
        d = min(d, max(edge + max(0.05 * s, fp), hgt - (Hprev + 0.36 * s)));
        s *= 0.5;
    }
    return d;
}

// ------------------------------------------------------------------ ships
// Original small-craft design: wedge-nosed slab hull, twin outboard drive
// pods, dorsal heat fin. Local frame: x forward, y up, z right; L = length.
float sdShip(vec3 q, float L, float cls, bool wantInfo, INOUT(SInfo) info) {
    q = q / L;
    float hull = sdBox3(q - vec3(-0.05, 0.0, 0.0), vec3(0.42, 0.07, 0.13));
    hull = max(hull, (q.x + abs(q.z) * 1.6 + abs(q.y) * 1.2 - 0.48) * 0.6);   // wedge nose
    float spine = sdBox3(q - vec3(-0.12, 0.09, 0.0), vec3(0.22, 0.03, 0.035));
    float pods = length(vec2(q.y + 0.01, abs(q.z) - 0.2)) - 0.055;
    pods = max(pods, abs(q.x + 0.25) - 0.2);
    float fin = sdBox3(q - vec3(-0.32, 0.12, 0.0), vec3(0.09, 0.07, 0.008));
    float d = min(min(hull, spine), min(pods, fin));
    if (cls > 0.5) {   // freighter: container blocks along the spine
        float cont = sdBox3(vec3(mod(q.x + 0.3, 0.12) - 0.06, q.y - 0.02, abs(q.z) - 0.0), vec3(0.05, 0.08, 0.16));
        cont = max(cont, abs(q.x + 0.05) - 0.3);
        d = min(d, cont);
    }
    if (wantInfo) {
        info.mat = 4.0; info.aux = cls;
        // engine glow on the rear faces of the pods
        float eng = (q.x < -0.43 && abs(abs(q.z) - 0.2) < 0.06 && abs(q.y + 0.01) < 0.06) ? 1.0 : 0.0;
        info.hv = eng;
        info.scale = L;
    }
    return d * L;
}

// ------------------------------------------------------------------ hero ships
// Three original designs, local frame in units of the ship length:
// x forward, y up, z right, centre at the origin, all parts within 0.6.
//   2  "Ringläufer"   interceptor (~45 m): slim dart, annular shroud around
//                     the single drive, three struts, canards, glazed canopy
//   3  "Pflugfregatte" frigate (~280 m): broad hammer bow plate on a modular
//                     neck, bevelled drive hull, X radiators, four nozzles
//   4  "Lastträger"    tender (km class): open truss spine with clamped cargo
//                     drums, offset command block, twin tanks, broad
//                     radiator wings, hexagonal drive with three nozzles
// code (SInfo.hv integer part): 0 hull plate, 1 dark structure, 2 glazing,
// 3 engine throat, 4 radiator, 5 cargo drum (fraction: per-part hash)
float sdCylX(vec3 q, float xc, float hx, float r) {
    vec2 dd = vec2(length(vec2(q.y, q.z)) - r, abs(q.x - xc) - hx);
    return min(max(dd.x, dd.y), 0.0) + length(max(dd, 0.0));
}
float sdEllipsoid(vec3 q, vec3 r) {
    float k0 = length(q / r);
    float k1 = length(q / (r * r));
    return k0 * (k0 - 1.0) / max(k1, 1e-6);
}
// fold (y, z) into the sector of three spokes at 90, 210 and 330 degrees:
// x = radial distance along the nearest spoke, y = tangential offset
vec2 spoke3(float y, float z) {
    float a = atan(y, z) - 0.5 * PI;
    float sec = floor(a / (TAU / 3.0) + 0.5);
    float da = a - sec * (TAU / 3.0);
    float rho = length(vec2(y, z));
    return vec2(rho * cos(da), rho * sin(da));
}

float heroRing(vec3 q, float fpL, OUT(float) code) {
    code = 0.0;
    float rho = length(vec2(q.y, q.z));
    // fuselage: flattened tapered body with a dorsal ridge
    float body = sdRoundCone(vec3(q.x, q.y * 1.5, q.z), vec3(-0.30, 0.0, 0.0), vec3(0.40, 0.0, 0.0), 0.072, 0.016) / 1.5;
    float ridge = sdBox3(q - vec3(-0.06, 0.035, 0.0), vec3(0.20, 0.022, 0.011));
    float d = min(body, ridge);
    // canopy
    float can = sdEllipsoid(q - vec3(0.17, 0.036, 0.0), vec3(0.09, 0.03, 0.034));
    if (can < d) { d = can; code = 2.0; }
    // annular shroud around the drive, slightly conical
    float Rr = 0.205 + 0.12 * (q.x + 0.40);
    float ring = sdBox2(vec2(rho - Rr, q.x + 0.40), vec2(0.013, 0.07)) * 0.97;
    if (ring < d) { d = ring; code = 0.0; }
    // three struts
    vec2 sp = spoke3(q.y, q.z);
    float strut = sdBox3(vec3(q.x + 0.38, sp.x - 0.13, sp.y), vec3(0.045, 0.085, 0.008));
    if (strut < d) { d = strut; code = 1.0; }
    // nozzle bell, open to the rear; the bore also cuts the body's tail
    float noz = sdCylX(q, -0.335, 0.035, 0.06);
    if (noz < d) { d = noz; code = 1.0; }
    float bore = sdCylX(q, -0.37, 0.05, 0.046);
    if (-bore > d) { d = -bore; code = (q.x > -0.33 && rho < 0.047) ? 3.0 : 1.0; }
    // canards and twin barrels, only while they are wider than a pixel
    if (fpL < 0.012) {
        float cn = sdBox3(vec3(q.x - 0.22 + (abs(q.z) - 0.05) * 0.6, q.y + 0.01, abs(q.z) - 0.10), vec3(0.025, 0.004, 0.05)) * 0.85;
        if (cn < d) { d = cn; code = 0.0; }
    }
    if (fpL < 0.008) {
        float br = max(length(vec2(q.y + 0.035, abs(q.z) - 0.04)) - 0.007, abs(q.x - 0.285) - 0.185);
        if (br < d) { d = br; code = 1.0; }
    }
    return d;
}

float heroFrigate(vec3 q, float fpL, OUT(float) code) {
    code = 0.0;
    float ay = abs(q.y); float az = abs(q.z);
    // aft drive hull, bevelled
    float aft = sdBox3(q - vec3(-0.23, 0.0, 0.0), vec3(0.19, 0.075, 0.095));
    aft = max(aft, (ay + az - 0.135) * 0.7071);
    float d = aft;
    // neck with a row of modules
    float neck = sdBox3(q - vec3(0.12, 0.0, 0.0), vec3(0.18, 0.04, 0.05));
    float mx = mod(q.x, 0.06) - 0.03;
    float mods = max(sdBox3(vec3(mx, q.y, q.z), vec3(0.022, 0.055, 0.062)), abs(q.x - 0.14) - 0.15);
    d = min(d, min(neck, mods));
    // hammer bow: plate widening forward, bevelled, notched at the front
    float bow = max(max(abs(q.x - 0.39) - 0.11, ay - 0.045), (az - (0.16 + (q.x - 0.28) * 0.4)) * 0.93);
    bow = max(bow, (ay + az * 0.25 - 0.09) * 0.97);
    bow = max(bow, -sdBox2(vec2(q.x - 0.50, az), vec2(0.03, 0.04)));
    d = min(d, bow);
    // bridge tower
    float tw = sdBox3(q - vec3(-0.10, 0.10, 0.0), vec3(0.05, 0.03, 0.03));
    d = min(d, tw);
    // X radiators
    float sd = (ay + az) * 0.7071; float td = (ay - az) * 0.7071;
    float sw = sd - 0.09;
    float rad = max(max(abs(td) - 0.004, max(sd - 0.30, -sw)), max((q.x - (-0.16 - sw * 0.55)) * 0.87, ((-0.40 - sw * 0.25) - q.x) * 0.97));
    if (rad < d) { d = rad; code = 4.0; }
    // four nozzles
    vec3 qn = vec3(q.x + 0.45, ay - 0.045, az - 0.05);
    float nz = max(sdCylX(qn, 0.0, 0.035, 0.036), -sdCylX(qn, -0.03, 0.05, 0.027));
    if (nz < d) { d = nz; code = (qn.x > 0.012 && length(vec2(qn.y, qn.z)) < 0.028) ? 3.0 : 1.0; }
    return d;
}

float heroTender(vec3 q, float fpL, OUT(float) code) {
    code = 1.0;
    float ay = abs(q.y); float az = abs(q.z);
    // spine: open truss near, solid box far (blended while the bays shrink below a pixel)
    float sx = abs(q.x + 0.03) - 0.37;
    float solid = max(max(ay, az) - 0.022, sx);
    float d = solid;
    if (fpL < 0.02) {
        float lng = sdBox2(vec2(ay - 0.019, az - 0.019), vec2(0.003, 0.003));
        float fx = mod(q.x, 0.03) - 0.015;
        float frame = max(abs(fx) - 0.002, max(max(ay, az) - 0.022, 0.016 - max(ay, az)));
        float pipe = length(vec2(q.y, q.z)) - 0.008;
        float truss = max(min(min(lng, frame), pipe), sx);
        d = mix(truss, solid, smoothstep(0.012, 0.02, fpL));
    }
    // cargo drums: five bays of up to four drums, some bays incomplete
    float ci = clamp(floor((q.x + 0.2425) / 0.105), 0.0, 4.0);
    float lxc = q.x - (-0.19 + ci * 0.105);
    float cj = clamp(ci + (lxc > 0.0 ? 1.0 : -1.0), 0.0, 4.0);
    for (int jj = 0; jj < 2; jj++) {
        float cc = jj == 0 ? ci : cj;
        if (jj == 1 && cj == ci) break;
        float xc = -0.19 + cc * 0.105;
        for (int m = 0; m < 4; m++) {
            float sy = (m == 0 || m == 1) ? 1.0 : -1.0;
            float sz = (m == 0 || m == 2) ? 1.0 : -1.0;
            uint hd = hash3i(int(cc), m, 404);
            if (u01(hd) > 0.82) continue;
            float dr = sdCylX(q - vec3(xc, 0.055 * sy, 0.055 * sz), 0.0, 0.045, 0.032);
            if (dr < d) { d = dr; code = 5.0 + 0.9 * u01(hashu(hd)); }
        }
        // saddle cross
        float sad = min(sdBox3(vec3(q.x - xc, q.y, q.z), vec3(0.004, 0.09, 0.012)), sdBox3(vec3(q.x - xc, q.y, q.z), vec3(0.004, 0.012, 0.09)));
        if (sad < d) { d = sad; code = 1.0; }
    }
    // command block with bridge, offset to starboard
    float cmd = sdBox3(q - vec3(0.40, 0.0, 0.025), vec3(0.06, 0.045, 0.06));
    cmd = max(cmd, (abs(q.y) + abs(q.z - 0.025) - 0.09) * 0.7071);
    cmd = min(cmd, sdBox3(q - vec3(0.425, 0.058, 0.035), vec3(0.03, 0.018, 0.035)));
    if (cmd < d) { d = cmd; code = 0.0; }
    if (fpL < 0.01) {
        float sp = max(length(vec2(q.y + 0.025, q.z + 0.03)) - 0.0025, abs(q.x - 0.47) - 0.03);
        if (sp < d) { d = sp; code = 1.0; }
    }
    // twin propellant tanks
    float tk = length(vec3(max(abs(q.x + 0.31) - 0.07, 0.0), q.y, az - 0.115)) - 0.05;
    if (tk < d) { d = tk; code = 0.0; }
    // radiator wings on booms
    float rp = max(max(ay - 0.0015, abs(q.x + 0.14) - 0.08), abs(az - 0.255) - 0.085);
    if (rp < d) { d = rp; code = 4.0; }
    float boom = max(length(vec2(q.y, q.x + 0.14)) - 0.005, az - 0.25);
    if (boom < d) { d = boom; code = 1.0; }
    // hexagonal drive section and three nozzles
    float hx = max(max(az * 0.866 + ay * 0.5, ay) - 0.075, abs(q.x + 0.45) - 0.05);
    if (hx < d) { d = hx; code = 1.0; }
    vec2 sp3 = spoke3(q.y, q.z);
    vec3 qn = vec3(q.x + 0.52, sp3.x - 0.045, sp3.y);
    float nz = max(sdCylX(qn, 0.0, 0.02, 0.03), -sdCylX(qn, -0.02, 0.03, 0.022));
    if (nz < d) { d = nz; code = (qn.x > 0.004 && length(vec2(qn.y, qn.z)) < 0.023) ? 3.0 : 1.0; }
    return d;
}

float sdHero(vec3 q, float cls, float fpL, OUT(float) code) {
    if (cls < 2.5) return heroRing(q, fpL, code);
    if (cls < 3.5) return heroFrigate(q, fpL, code);
    return heroTender(q, fpL, code);
}

// per class: exit plane x, plume length, nozzle count, ring radius, nozzle
// radius (units of the ship length) and plume colour
void heroDrive(float cls, OUT(float) xe, OUT(float) plen, OUT(int) nN, OUT(float) ringR, OUT(float) rn, OUT(vec3) pcol) {
    if (cls < 1.5) { xe = -0.47; plen = 1.0; nN = 2; ringR = 0.2; rn = 0.05; pcol = vec3(0.55, 0.75, 1.0); return; }
    if (cls < 2.5) { xe = -0.37; plen = 1.5; nN = 1; ringR = 0.0; rn = 0.036; pcol = vec3(0.45, 0.72, 1.0); return; }
    if (cls < 3.5) { xe = -0.485; plen = 1.2; nN = 4; ringR = 0.067; rn = 0.022; pcol = vec3(0.52, 0.62, 1.0); return; }
    xe = -0.54; plen = 0.6; nN = 3; ringR = 0.045; rn = 0.02; pcol = vec3(1.0, 0.66, 0.38);
}
// offset of nozzle k in the (y, z) plane of the ship
vec2 heroNozzle(float cls, int k, float ringR) {
    if (cls < 1.5) return vec2(-0.01, k == 0 ? -0.2 : 0.2);
    if (cls < 2.5) return vec2(0.0, 0.0);
    if (cls < 3.5) return vec2((k == 0 || k == 1) ? 0.045 : -0.045, (k == 0 || k == 2) ? 0.05 : -0.05);
    float a = 0.5 * PI + float(k) * (TAU / 3.0);
    return vec2(ringR * sin(a), ringR * cos(a));
}

// traffic lanes in the trench, ships ride with the time-shifted domain
float trenchTraffic(float u, float v, float tz, float time, bool wantInfo, INOUT(SInfo) info) {
    float d = 1e9;
    for (int j = 0; j < 7; j++) {
        uint h = hash3i(j, 77, 5);
        float laneZ = (u01(h) - 0.5) * 0.55;
        float laneV = -0.2 - 0.85 * u01(hashu(h + 1u));
        float dir = u01(hashu(h + 2u)) < 0.45 ? -1.0 : 1.0;
        float spd = (0.08 + 0.25 * u01(hashu(h + 3u))) * dir;
        float spacing = 1.2 + 2.5 * u01(hashu(h + 4u));
        float L = 0.035 + 0.12 * u01(hashu(h + 5u)) * u01(hashu(h + 6u));
        float cls = L > 0.09 ? 1.0 : 0.0;
        float dz = tz - laneZ; float dv = v - laneV;
        float lat2 = dz * dz + dv * dv;
        if (lat2 > (L * 0.6 + d) * (L * 0.6 + d) && lat2 > 0.0) {
            d = min(d, sqrt(lat2) - L * 0.6);
            continue;
        }
        float uu = u - spd * time;
        float cell = floor(uu / spacing);
        float lx = uu - (cell + 0.5) * spacing;
        uint hc = hash3i(int(cell), j, 11);
        if (u01(hc) < 0.75) {
            lx -= (u01(hashu(hc)) - 0.5) * (spacing - L * 1.5);
            vec3 q = vec3(lx * dir, dv, dz * dir);
            float ds;
            SInfo si = info;
            if (dot(q, q) > L * L) { ds = length(q) - L * 0.6; si.mat = 4.0; si.hv = 0.0; si.aux = cls; si.scale = L; }
            else ds = sdShip(q, L, cls, wantInfo, si);
            if (ds < d) { d = ds; if (wantInfo) info = si; }
        }
        // ships of neighbouring cells: longitudinal gap, but never closer than the lane tube
        d = min(d, max(max(0.5 * spacing - abs(lx) - L, 0.0) + L * 0.3, sqrt(lat2) - L * 0.6));
    }
    return d;
}

// ------------------------------------------------------------------ station
float sdStation(vec3 p, float fp, float time, bool wantInfo, INOUT(SInfo) info) {
    float r = length(p);
    float y = r - SR;
    float d = 1e9;

    // --- crown: six emitter spires around a polar bore
    float dCrown = 1e9;
    if (p.y > 55.0) {
        float a = atan(p.z, p.x);
        float sec = floor((a - PI / 6.0) / (PI / 3.0) + 0.5);
        float ac = sec * (PI / 3.0) + PI / 6.0;
        float ca = cos(ac); float sa = sin(ac);
        // rotate into sector frame: x outward horizontal, z tangential
        vec3 q = vec3(p.x * ca + p.z * sa, p.y, -p.x * sa + p.z * ca);
        vec3 B = vec3(18.4, 77.4, 0.0);
        vec3 T = vec3(13.2, 92.6, 0.0);
        float sp = sdRoundCone(q, B, T, 2.1, 0.45);
        // emitter collar near the tip
        vec3 qc = q - vec3(13.9, 90.4, 0.0);
        float collar = sdBox3(qc, vec3(1.1, 0.35, 1.1));
        // buttress fins
        float fin = sdBox3(q - vec3(16.5, 80.5, 0.0), vec3(2.5, 3.2, 0.18));
        fin = max(fin, -(q.y - 77.0) + (q.x - 13.0) * 0.4 - 5.0);
        dCrown = min(min(sp, collar), fin);
        if (wantInfo && dCrown < d) { info.mat = 3.0; info.hv = u01(hashu(uint(int(sec) + 20))); info.scale = 1.0; info.aux = 0.0; }
    }
    if (y > CAPH + 0.3) {
        return min(y - CAPH, dCrown);
    }

    float lat = asin(clamp(p.y / r, -1.0, 1.0));
    float lon = atan(p.z, p.x);
    float cl = cos(lat);
    float arcZ = lat * SR;

    // district map: controls greeble density, avoids uniform busyness
    vec3 un = p * (1.0 / r);
    float dens = smoothstep(0.30, 0.72, vnoise(un * 9.0 + vec3(3.0, 1.0, 7.0)) * 0.7 + vnoise(un * 31.0) * 0.3);

    // --- meridional ribs
    float dl = lon - (floor((lon - PI / 6.0) / (PI / 3.0) + 0.5) * (PI / 3.0) + PI / 6.0);
    float xr = dl * SR * cl;
    float rib = max(sdBox2(vec2(abs(xr), y - 0.45), vec2(1.3, 0.45)), (abs(xr) + y - 1.95) * 0.7071);
    float latEnd = max(arcZ - 1.335 * SR, -0.96 * SR - arcZ);
    rib = max(rib, latEnd);
    float H0 = (abs(xr) < 1.3 && latEnd < 0.0) ? 0.9 : 0.0;

    d = min(y, rib);
    if (wantInfo) { info.mat = 0.0; info.hv = 0.5; info.scale = 3.0; info.aux = 0.0; }

    SInfo gi0 = info;
    float g = hullGreebles(lon, arcZ, cl, y, H0, fp, dens, wantInfo, gi0);
    if (g < d) { d = g; if (wantInfo) { info = gi0; info.mat = 0.0; } }

    // latitude grooves every 10 degrees
    float gi = floor(lat / (PI / 18.0) + 0.5);
    if (abs(gi) > 0.5 && abs(gi) < 5.5) {
        float dz = abs(arcZ - gi * (PI / 18.0) * SR);
        float cut = max(dz - 0.28, -0.35 - y);
        d = max(d, -cut);
    }
    // polar bore
    if (p.y > 60.0) {
        float rh = length(vec2(p.x, p.z));
        float cut = max(rh - 9.0, (SR - 5.5) - p.y);
        float dd = max(d, -cut);
        if (wantInfo && dd > d + 1e-6) { info.mat = 6.0; info.hv = rh / 9.0; info.scale = 1.0; }
        d = dd;
    }

    // south keel hub: hexagonal plateau with radial spokes and a drive ring
    if (p.y < -55.0) {
        float hx = abs(p.x); float hz = abs(p.z);
        float hexd = max(hx * 0.866025 + hz * 0.5, hz) - 15.0;
        float hub = max(hexd, (-p.y) - 80.6);
        // stepped inner terrace
        float inner = max(max(hx * 0.866025 + hz * 0.5, hz) - 9.0, (-p.y) - 81.1);
        hub = min(hub, inner);
        // drive well
        float rh = length(vec2(p.x, p.z));
        float well = max(rh - 4.5, -p.y - 77.0);
        hub = max(hub, -well);
        // spokes from the hex corners
        float ang = atan(p.z, p.x);
        float sa = mod(ang + PI / 6.0, PI / 3.0) - PI / 6.0;
        float spk = max(abs(sa) * rh - 1.1, y - 0.7);
        spk = max(spk, p.y + 46.0);
        hub = min(hub, spk);
        if (hub < d) { d = hub; if (wantInfo) { info.mat = (rh < 4.6 && -p.y < 77.5) ? 7.0 : 0.0; info.hv = 0.4; info.scale = 3.0; } }
    }
    // equatorial trench
    float tz = arcZ;
    float trench = max(abs(tz) - TR_HW, -TR_D - y);
    if (-trench > d) { d = -trench; if (wantInfo) info.mat = (y < -TR_D + 0.01) ? 2.0 : 1.0; }
    else d = max(d, -trench);

    // everything below lies under the rim (y < -0.03): above y = 0.05 the
    // height itself bounds it, so the reliefs never act as phantom occluders
    if (abs(tz) < TR_HW + 0.3 && y >= 0.05) d = min(d, y);
    if (abs(tz) < TR_HW + 0.3 && y < 0.05 && y > -TR_D - 0.2) {
        float u = lon * SR;
        bool noTraffic = U.misc.w > 0.5;
        // wall relief
        float nW = TR_HW - abs(tz);
        float wseed = tz > 0.0 ? 5.0 : 9.0;
        SInfo wi = info;
        float dw = gridGreebles(vec2(u, y), nW, 0.16, 9, int(wseed), fp, 0.62, -TR_D + 0.02, 0.0, wantInfo, wi);
        // horizontal pipe runs and catwalk ledges
        for (int i = 0; i < 3; i++) {
            float vp = -0.17 - 0.29 * float(i);
            float rp = 0.006 + 0.004 * float(i);
            dw = min(dw, length(vec2(y - vp, nW - rp)) - rp);
        }
        dw = min(dw, max(abs(y + 0.5) - 0.004, nW - 0.026));
        dw = min(dw, max(abs(y + 0.86) - 0.005, nW - 0.034));
        if (dw < d) { d = dw; if (wantInfo) { info = wi; info.mat = 1.0; } }
        // floor relief
        SInfo fi = info;
        float df = gridGreebles(vec2(u, tz), y + TR_D, 0.12, 8, 31, fp, 0.55, -TR_HW, TR_HW, wantInfo, fi);
        if (df < d) { d = df; if (wantInfo) { info = fi; info.mat = 2.0; } }
        // bridges spanning the trench
        float bc = floor(u / 3.1);
        float bl = u - (bc + 0.5) * 3.1;
        uint hb = hash3i(int(bc), 3, 99);
        if (u01(hb) < 0.7) {
            float bw = 0.03 + 0.08 * u01(hashu(hb));
            float bv = -0.08 - 0.3 * u01(hashu(hb + 1u));
            float bt = 0.015 + 0.03 * u01(hashu(hb + 2u));
            float db = sdBox3(vec3(bl, y - bv, tz), vec3(bw, bt, TR_HW + 0.05));
            // truss cut-outs
            db = max(db, -sdBox3(vec3(mod(bl, bw * 0.5) - bw * 0.25, y - bv, mod(tz, 0.05) - 0.025), vec3(bw * 0.17, bt * 0.6, 0.018)));
            if (db < d) { d = db; if (wantInfo) { info.mat = 5.0; info.hv = u01(hb); info.scale = bw; } }
        }
        d = min(d, max(1.55 - abs(bl) - 0.12, 0.0) + 0.05);
        // traffic
        if (!noTraffic) {
            SInfo ti = info;
            float dt = trenchTraffic(u, y, tz, time, wantInfo, ti);
            if (dt < d) { d = dt; if (wantInfo) info = ti; }
        }
    }
    return min(d, dCrown);
}

// hero ships, frames supplied per frame (shipPos/shipDir/shipUp). Classes
// 0/1 are the small traffic craft, 2-4 the hero designs above.
float sdHeroShips(vec3 p, float fp, bool wantInfo, INOUT(SInfo) info) {
    float d = 1e9;
    int n = int(U.misc.x);
    for (int i = 0; i < 16; i++) {
        if (i >= n) break;
        vec3 c = xyz(U.shipPos[i]);
        float L = U.shipPos[i].w;
        vec3 q = p - c;
        float dc = length(q);
        if (dc > L) { d = min(d, dc - L * 0.6); continue; }
        vec3 f = xyz(U.shipDir[i]);
        vec3 up = xyz(U.shipUp[i]);
        vec3 rt = cross(f, up);
        vec3 ql = vec3(dot(q, f), dot(q, up), dot(q, rt));
        float cls = U.shipDir[i].w;
        float ds;
        if (cls > 1.5) {
            float code;
            ds = sdHero(ql * (1.0 / L), cls, fp / L, code) * L;
            if (wantInfo && ds < d) { info.mat = 8.0; info.aux = float(i); info.hv = code; info.scale = L; }
        } else {
            SInfo tmp = info;
            ds = sdShip(ql, L, cls, wantInfo, tmp);
            if (wantInfo && ds < d) info = tmp;
        }
        d = min(d, ds);
    }
    return d;
}

float sdScene(vec3 p, float fp, bool wantInfo, INOUT(SInfo) info) {
    float d = 1e9;
    float r2 = dot(p, p);
    if (r2 < BOUND_R * BOUND_R) d = sdStation(p, fp, U.res.z, wantInfo, info);
    else d = sqrt(r2) - BOUND_R + 0.5;
    if (U.misc.x > 0.5 && gShipRay > 0.5) {
        SInfo tmp = info;
        float ds = sdHeroShips(p, fp, wantInfo, tmp);
        if (ds < d) { d = ds; if (wantInfo) info = tmp; }
    }
    return d;
}

// ------------------------------------------------------------------ helpers
vec2 raySphere(vec3 ro, vec3 rd, vec3 c, float rad) {
    vec3 oc = ro - c;
    float b = dot(oc, rd);
    float cc = dot(oc, oc) - rad * rad;
    float hh = b * b - cc;
    if (hh < 0.0) return vec2(-1.0, -1.0);
    hh = sqrt(hh);
    return vec2(-b - hh, -b + hh);
}

vec3 sunCol() { return vec3(1.0, 0.94, 0.86) * U.sunDir.w; }

// ------------------------------------------------------------------ background
vec3 background(vec3 rd) {
    vec3 col = vec3(0.0);
    // nebula / galactic band
    float bd0 = dot(rd, normalize(vec3(0.3, 0.55, -0.78))) * 3.2;
    float band = exp(-bd0 * bd0);
    float n1 = fbm(rd * 3.0 + vec3(5.0, 2.0, 1.0), 4);
    float n2 = fbm(rd * 7.0 + vec3(1.0, 8.0, 3.0), 3);
    col += vec3(0.004, 0.005, 0.009) * (0.5 + n1);
    col += band * (vec3(0.030, 0.024, 0.040) * n1 * n1 * 2.0 + vec3(0.010, 0.020, 0.030) * n2);
    col += vec3(0.020, 0.008, 0.016) * smoothstep(0.55, 0.85, n2) * (0.4 + band);
    // stars: two layers on jittered direction grids
    float pa = U.res.w;
    for (int L = 0; L < 2; L++) {
        float sc = L == 0 ? 90.0 : 260.0;
        vec3 g = rd * sc;
        vec3 c = floor(g);
        uint h = hash3i(int(c.x), int(c.y), int(c.z) + L * 1000);
        vec3 sp = c + vec3(u01(h), u01(hashu(h + 1u)), u01(hashu(h + 2u)));
        vec3 sd = normalize(sp);
        float ang = length(rd - sd);
        float m = u01(hashu(h + 3u));
        float br = (L == 0 ? 2.5 : 0.7) * pow(m, L == 0 ? 70.0 : 160.0);
        float sz = pa * 0.75;
        float s = br * exp(-(ang * ang) / (sz * sz));
        float tcol = u01(hashu(h + 4u));
        col += s * mix(vec3(1.0, 0.75, 0.55), vec3(0.65, 0.8, 1.0), tcol);
    }
    // sun
    float sd2 = dot(rd, xyz(U.sunDir));
    col += sunCol() * (smoothstep(0.99996, 0.99999, sd2) * 400.0 + pow(max(sd2, 0.0), 800.0) * 6.0 + pow(max(sd2, 0.0), 40.0) * 0.08);
    return col;
}

// ------------------------------------------------------------------ planet
// Physical-ish planet for a view at 10-16 km per pixel: an elevation field
// (continental shelves, plateaus, folded mountain belts) that only shows
// through its shading, biomes from moisture/latitude/height, a cloud layer at
// HCL km seen with parallax and casting shadows, and single-scattering
// Rayleigh/Mie atmosphere with the planet's shadow and reddened sunlight.
KCONST float HCL = 9.0;          // cloud layer altitude [km]
KCONST float ATM_TOP = 95.0;     // top of the scattering atmosphere [km]
KCONST float HR = 9.0;           // Rayleigh scale height [km]
KCONST float HM = 1.6;           // Mie scale height [km]
KCONST float PALB = 0.55;        // exposure of the planet (same as the CP1 look)

// rotation axis, tilted so the camera (looking along +y) sees tropics and
// mid-latitudes instead of a pole; returns (east, latitude sine, north-ish)
vec3 planetFrame(vec3 n) {
    vec3 ax = normalize(vec3(0.80, 0.30, 0.52));
    vec3 e1 = normalize(cross(ax, vec3(0.0, 1.0, 0.0)));
    vec3 e2 = cross(e1, ax);
    return vec3(dot(n, e1), dot(n, ax), dot(n, e2));
}

// ray/sphere for far spheres: through the point of closest approach, so the
// chord stays exact at the limb even 12 000 km away (b*b - c cancels in float)
vec2 raySphereFar(vec3 ro, vec3 rd, vec3 c, float rad) {
    vec3 oc = c - ro;
    float tc = dot(oc, rd);
    vec3 dv = oc - rd * tc;
    float hh = rad * rad - dot(dv, dv);
    if (hh < 0.0) return vec2(-1.0, -1.0);
    hh = sqrt(hh);
    return vec2(tc - hh, tc + hh);
}

float continent(vec3 n) {
    vec3 w = vec3(fbm(n * 2.0 + vec3(11.0, 3.0, 5.0), 3), fbm(n * 2.0 + vec3(1.0, 13.0, 2.0), 3), fbm(n * 2.0 + vec3(7.0, 5.0, 17.0), 3));
    return fbm(n * 3.2 + w * 1.4 + vec3(2.0, 7.0, 1.0), 7);
}

float ridged(vec3 p, int oct) {
    float s = 0.0; float a = 0.5; float pr = 1.0;
    for (int i = 0; i < 8; i++) {
        if (i >= oct) break;
        float v = 1.0 - abs(2.0 * vnoise(p) - 1.0);
        v = v * v;
        s += a * v * pr;
        pr = clamp(v * 1.6, 0.0, 1.0);   // detail sits on the ridges
        p = p * 2.07 + vec3(3.1, 1.7, 5.3);
        a *= 0.5;
    }
    return s;
}

// octave count from the footprint: finest wavelength ~3 pixels
int planetOct(float fpkm, float baseFreq) {
    float lam = 6.2832 * PR / baseFreq;
    return int(clamp(log2(lam / (3.0 * fpkm)), 1.0, 7.0));
}

// elevation above sea level [km] (oceans 0); c = continent(n)
float planetHeight(vec3 n, float c, int oct) {
    float land = smoothstep(0.495, 0.56, c);
    float base = land * (0.25 + 1.6 * smoothstep(0.56, 0.82, c));
    float belt = 1.0 - smoothstep(0.02, 0.16, abs(fbm(n * 2.6 + vec3(5.0, 1.0, 8.0), 3) - 0.5));
    float r = ridged(n * 14.0, oct);
    return base + land * r * (0.7 + 5.0 * belt);
}

float planetClouds(vec3 n, int oct) {
    vec3 cw = vec3(fbm(n * 3.0 + vec3(3.0), 3), fbm(n * 3.0 + vec3(9.0), 3), fbm(n * 3.0 + vec3(5.0, 1.0, 2.0), 3));
    float base = fbm(n * 5.5 + cw * 2.2 + vec3(9.0, 1.0, 4.0), oct);
    // climate bands: wet equator and storm belts near +-50 deg, dry subtropics
    vec3 nf = planetFrame(n);
    float lat = abs(nf.y);
    float band = 0.55 * exp(-lat * lat / 0.02) + 0.6 * exp(-(lat - 0.76) * (lat - 0.76) / 0.02) - 0.5 * exp(-(lat - 0.42) * (lat - 0.42) / 0.012);
    float thr = 0.53 - 0.08 * band;
    float cl = smoothstep(thr, thr + 0.22, base);
    // cirrus: streaks stretched along the latitude circles
    vec3 cq = nf + (cw - vec3(0.5)) * 0.35;   // bend the streaks with the flow
    float ci = fbm(vec3(cq.x * 4.0, cq.y * 18.0, cq.z * 4.0) + cw * 3.0, min(oct, 4));
    cl = max(cl, smoothstep(0.55, 0.8, ci) * 0.3 * smoothstep(0.2, 0.6, base));
    return cl;
}

vec3 planetGround(vec3 n, float c, float h, INOUT(float) water) {
    float land = smoothstep(0.495, 0.505, c);
    water = 1.0 - land;
    vec3 ocean = mix(vec3(0.006, 0.018, 0.042), vec3(0.016, 0.055, 0.07), smoothstep(0.40, 0.495, c));
    float lat = abs(planetFrame(n).y);
    // dry subtropics, wet equator and mid-latitudes, drier inland
    float moist = fbm(n * 5.0 + vec3(4.0), 4) + (0.6 - c) * 0.25
                - 0.12 * exp(-(lat - 0.4) * (lat - 0.4) / 0.015) + 0.08 * exp(-lat * lat / 0.02);
    float temp = 1.0 - lat * 1.15 - h * 0.09 + (fbm(n * 3.0 + vec3(8.0), 3) - 0.5) * 0.25;
    vec3 desert = vec3(0.30, 0.235, 0.15);
    vec3 steppe = vec3(0.09, 0.10, 0.05);
    vec3 forest = vec3(0.035, 0.065, 0.028);
    vec3 tundra = vec3(0.12, 0.11, 0.095);
    vec3 g = mix(desert, steppe, smoothstep(0.28, 0.36, moist));
    g = mix(g, forest, smoothstep(0.38, 0.47, moist) * smoothstep(0.25, 0.45, temp));
    g = mix(g, tundra, 1.0 - smoothstep(0.12, 0.3, temp));
    g = mix(g, vec3(0.14, 0.13, 0.12), smoothstep(1.8, 3.2, h));          // bare rock
    float snow = max(1.0 - smoothstep(0.02, 0.1, temp), smoothstep(3.8, 4.8, h + (vnoise(n * 300.0) - 0.5) * 1.2));
    g = mix(g, vec3(0.72, 0.74, 0.78), snow);
    // sea ice at the poles
    ocean = mix(ocean, vec3(0.6, 0.63, 0.68), smoothstep(0.9, 0.95, lat + (fbm(n * 9.0, 3) - 0.5) * 0.12));
    return mix(ocean, g, land);
}

// albedo with clouds mixed in, for the fragments of the broken planet
vec3 planetSurface(vec3 n, vec3 L, float night, INOUT(float) spec) {
    float c = continent(n);
    float h = planetHeight(n, c, 4);
    float water = 0.0;
    vec3 col = planetGround(n, c, h, water);
    float cl = planetClouds(n, 5);
    spec = water * (1.0 - cl) * 0.6;
    return mix(col, vec3(0.62, 0.63, 0.66), cl * 0.85);
}

vec3 planetCityLights(vec3 n) {
    float c = continent(n);
    float land = smoothstep(0.51, 0.55, c);
    float cities = smoothstep(0.62, 0.8, fbm(n * 40.0, 3)) * land * (1.0 - smoothstep(0.6, 0.8, abs(planetFrame(n).y)));
    return vec3(1.0, 0.62, 0.3) * cities * 0.06;
}

// optical depth from p towards the sun to the top of the atmosphere
// (Rayleigh, Mie); false when the planet blocks the sun
bool lightDepth(vec3 p, vec3 L, OUT(float) odR, OUT(float) odM) {
    vec3 PC = vec3(0.0, PLY, 0.0);
    vec3 q = p - PC;
    float r = length(q);
    float mu = dot(q, L) / r;
    odR = 0.0; odM = 0.0;
    // planet in the way
    if (mu < 0.0 && r * sqrt(max(1.0 - mu * mu, 0.0)) < PR) return false;
    float Rt = PR + ATM_TOP;
    float lt = -r * mu + sqrt(max(r * r * mu * mu - r * r + Rt * Rt, 0.0));
    float ds = lt / 6.0;
    for (int j = 0; j < 6; j++) {
        vec3 x = q + L * (ds * (float(j) + 0.5));
        float hx = max(length(x) - PR, 0.0);
        odR += exp(-hx / HR) * ds;
        odM += exp(-hx / HM) * ds;
    }
    return true;
}

KCONST vec3 BETA_R = vec3(5.8e-3, 13.5e-3, 33.1e-3);   // [1/km]
KCONST float BETA_M = 5.0e-3;

vec3 sunTrans(vec3 p, float atmA) {
    float odR; float odM;
    if (!lightDepth(p, xyz(U.sunDir), odR, odM)) return vec3(0.0);
    return exp(-(BETA_R * odR + vec3(BETA_M * 1.1 * odM)) * atmA);
}

// single scattering along rd from ro up to tMax; returns in-scattered light,
// trans = transmittance of the segment. atmA thins the atmosphere after the
// breakup; heat lights it orange from the impact side.
vec3 atmScatter(vec3 ro, vec3 rd, float tMax, float atmA, OUT(vec3) trans) {
    vec3 PC = vec3(0.0, PLY, 0.0);
    vec3 L = xyz(U.sunDir);
    trans = vec3(1.0);
    if (atmA < 0.002) return vec3(0.0);
    vec2 hs = raySphereFar(ro, rd, PC, PR + ATM_TOP);
    if (hs.y <= 0.0) return vec3(0.0);
    float t0 = max(hs.x, 0.0);
    float t1 = min(hs.y, tMax);
    if (t1 <= t0) return vec3(0.0);
    float mu = dot(rd, L);
    float phR = 0.0597 * (1.0 + mu * mu);
    float g = 0.76;
    float phM = 0.0796 * (1.0 - g * g) / pow(max(1.0 + g * g - 2.0 * g * mu, 1e-4), 1.5);
    vec3 impN = vec3(0.0, -1.0, 0.0);
    float heat = U.ev3.z;
    float ds = (t1 - t0) / 16.0;
    float odR = 0.0; float odM = 0.0;
    vec3 acc = vec3(0.0);
    for (int i = 0; i < 16; i++) {
        vec3 p = ro + rd * (t0 + ds * (float(i) + 0.5));
        vec3 q = p - PC;
        float r = length(q);
        float h = max(r - PR, 0.0);
        float dR = exp(-h / HR) * atmA;
        float dM = exp(-h / HM) * atmA;
        odR += dR * ds * 0.5; odM += dM * ds * 0.5;
        vec3 tv = exp(-(BETA_R * odR + vec3(BETA_M * 1.1 * odM)));
        float lR; float lM;
        if (lightDepth(p, L, lR, lM)) {
            vec3 tl = exp(-(BETA_R * lR + vec3(BETA_M * 1.1 * lM)) * atmA);
            acc += (BETA_R * (dR * phR) + vec3(BETA_M * dM * phM)) * tl * tv * ds;
        }
        if (heat > 0.0) {
            float side = max(dot(q / r, impN), 0.0);
            acc += vec3(1.0, 0.38, 0.1) * (dR * 0.004 + dM * 0.012) * heat * side * side * tv * ds / max(U.sunDir.w, 1e-3);
        }
        odR += dR * ds * 0.5; odM += dM * ds * 0.5;
    }
    trans = exp(-(BETA_R * odR + vec3(BETA_M * 1.1 * odM)));
    return acc * sunCol();
}

// fragments of the broken planet; x in planet radii, centred on planet.
// 64 Voronoi cone cells (planes through the centre against 12 neighbours), each split
// into two crust plates and a thick body. Every piece moves on its own; a bounding
// sphere per cell keeps the union exact, so tumbling pieces are never clipped.
KCONST float FRAG_CC = 0.62;

vec3 rotAx(vec3 v, vec3 ax, float ang) {
    float c = cos(ang); float s = sin(ang);
    return v * c + cross(ax, v) * s + ax * dot(ax, v) * (1.0 - c);
}

float cellPlanes(vec3 q, vec3 si, float packed, float best) {
    int v = int(packed);
    for (int s = 0; s < 3; s++) {
        int j = (v >> (6 * s)) & 63;
        best = max(best, dot(q, normalize(xyz(U.frag[j]) - si)));
    }
    return best;
}

float fragPiece(vec3 x, int i, int k, OUT(vec3) q) {
    vec3 si = xyz(U.frag[i]);
    float disp = U.frag[i].w;
    float tb = max(U.res.z - U.ev2.x, 0.0);
    uint h = hash3i(i, k, 71);
    float h0 = u01(h); float h1 = u01(hashu(h + 1u)); float h2 = u01(hashu(h + 2u));
    vec3 rv = vec3(u01(hash3i(i, 1, 5)) - 0.5, u01(hash3i(i, 2, 5)) - 0.5, u01(hash3i(i, 3, 5)) - 0.5);
    vec3 m = normalize(cross(si, normalize(rv)));
    vec3 ext = -si * disp * 0.15 * h0;
    if (k == 0) ext = si * disp * (0.12 + 0.2 * h0) + m * disp * 0.1;
    if (k == 1) ext = si * disp * (0.08 + 0.2 * h0) - m * disp * 0.1;
    vec3 cc = si * FRAG_CC;
    vec3 v = x - si * disp - xyz(U.fragOff[i]) - ext - cc;
    v = rotAx(v, xyz(U.fragRot[i]), U.fragRot[i].w);
    vec3 ax2 = normalize(vec3(h1 - 0.5, h2 - 0.5, h0 - 0.5) + vec3(0.01, 0.0, 0.0));
    v = rotAx(v, ax2, (h1 - 0.5) * 0.06 * tb * (k == 2 ? 0.3 : 1.0));
    q = v + cc;
    float lq = length(q);
    vec4 nb = U.fragNb[i];
    float df = -1e9;
    df = cellPlanes(q, si, nb.x, df);
    df = cellPlanes(q, si, nb.y, df);
    df = cellPlanes(q, si, nb.z, df);
    df = cellPlanes(q, si, nb.w, df);
    df = max(df, U.fragOff[i].w + (vnoise(q * 6.0) - 0.5) * 0.08 - lq);
    float rs = 0.86 + 0.06 * u01(hash3i(i, 9, 9)) + (vnoise(q * 5.0) - 0.5) * 0.06;
    if (k < 2) {
        df = max(df, rs - lq);
        float sp = dot(q, m) + (vnoise(q * 7.0 + vec3(3.0)) - 0.5) * 0.05;
        df = max(df, k == 0 ? -sp : sp);
    } else {
        df = max(df, lq - rs);
    }
    // rough fracture faces, smooth outer planet surface
    df += (vnoise(q * 11.0) - 0.5) * 0.012;
    return max(lq - 1.0, df);
}

float sdPlanetFrag(vec3 x, OUT(vec3) qOut, OUT(int) fid) {
    int n = int(U.misc.y);
    float d = 1e9;
    int c0 = -1; int c1 = -1; int c2 = -1; int c3 = -1; int c4 = -1;
    float e0 = 1e9; float e1 = 1e9; float e2 = 1e9; float e3 = 1e9; float e4 = 1e9;
    qOut = x; fid = 0;
    for (int i = 0; i < 64; i++) {
        if (i >= n) break;
        float db = length(x - xyz(U.fragB[i])) - U.fragB[i].w;
        if (db > 0.05) { d = min(d, db); continue; }
        // keep the five deepest candidates
        int ci = i; float ce = db;
        if (ce < e0) { float te = e0; int tc = c0; e0 = ce; c0 = ci; ce = te; ci = tc; }
        if (ce < e1) { float te = e1; int tc = c1; e1 = ce; c1 = ci; ce = te; ci = tc; }
        if (ce < e2) { float te = e2; int tc = c2; e2 = ce; c2 = ci; ce = te; ci = tc; }
        if (ce < e3) { float te = e3; int tc = c3; e3 = ce; c3 = ci; ce = te; ci = tc; }
        if (ce < e4) { float te = e4; int tc = c4; e4 = ce; c4 = ci; ce = te; ci = tc; }
        // a sixth overlapping cell is dropped: candidates are sorted by depth inside their bound,
        // the cell that actually holds x is almost always among the first five
    }
    for (int c = 0; c < 5; c++) {
        int i = c == 0 ? c0 : (c == 1 ? c1 : (c == 2 ? c2 : (c == 3 ? c3 : c4)));
        if (i < 0) continue;
        for (int k = 0; k < 3; k++) {
            vec3 qk;
            float dk = fragPiece(x, i, k, qk);
            if (dk < d) { d = dk; qOut = qk; fid = i; }
        }
    }
    return d;
}

vec3 magmaCol(float heat) {
    heat = clamp(heat, 0.0, 1.5);
    return vec3(1.0, 0.3, 0.05) * heat * heat * 1.6 + vec3(1.0, 0.7, 0.35) * pow(max(heat - 0.7, 0.0), 2.0) * 3.0;
}

// returns colour (rgb) and distance (w), w<0 when missed
vec4 renderPlanet(vec3 ro, vec3 rd, float tmax) {
    vec3 PC = vec3(0.0, PLY, 0.0);
    vec3 L = xyz(U.sunDir);
    float time = U.res.z;
    float te = time - U.ev.w;          // time since impact
    float tb = time - U.ev2.x;         // time since breakup
    vec3 impN = vec3(0.0, -1.0, 0.0);
    vec3 col = vec3(0.0);
    float tHit = -1.0;
    float atmA = U.ev3.x;

    if (tb < 0.0) {
        vec2 hs = raySphereFar(ro, rd, PC, PR);
        vec2 hc = raySphereFar(ro, rd, PC, PR + HCL);
        float fpkm = max(max(hs.x, hc.x) * U.res.w, 0.05);
        vec3 surf = vec3(0.0);
        float tSurf = 1e12;
        bool ground = hs.x > 0.0 && hs.x < tmax;
        if (ground) {
            tSurf = hs.x;
            vec3 P = ro + rd * hs.x;
            vec3 n = normalize(P - PC);
            // elevation and its gradient on the sphere -> shading normal
            int oct = planetOct(fpkm, 14.0);
            float c = continent(n);
            float h = planetHeight(n, c, oct);
            vec3 t1 = normalize(cross(n, abs(n.y) < 0.9 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0)));
            vec3 t2 = cross(n, t1);
            float e = max(fpkm * 1.2, 1.5) / PR;
            vec3 n1 = normalize(n + t1 * e); vec3 n2 = normalize(n + t2 * e);
            float h1 = planetHeight(n1, continent(n1), oct);
            float h2 = planetHeight(n2, continent(n2), oct);
            vec3 grad = (t1 * (h1 - h) + t2 * (h2 - h)) / (e * PR);
            vec3 nb = normalize(n - grad * 4.0);   // relief exaggerated x4 so it reads at 10 km/px
            float water = 0.0;
            vec3 alb = planetGround(n, c, h, water) * PALB;
            if (water > 0.5) nb = n;
            vec3 Ts = sunTrans(P + n * 0.2, atmA);
            // cloud shadow: where the sun ray from P crosses the cloud layer
            float ndl0 = dot(n, L);
            float shadow = 1.0;
            if (ndl0 > 0.0) {
                vec3 pc = P + L * (HCL / max(ndl0, 0.04));
                shadow = 1.0 - 0.8 * planetClouds(normalize(pc - PC), planetOct(fpkm, 5.5));
            }
            float ndl = max(dot(nb, L), 0.0);
            vec3 sky = vec3(0.016, 0.03, 0.06) * U.sunDir.w * clamp(ndl0 + 0.25, 0.0, 1.0) * atmA;
            surf = alb * (sunCol() * Ts * ndl * shadow + sky);
            // sun glint on open water (Blinn-Phong with Fresnel, rough with wind)
            if (water > 0.0 && ndl0 > 0.0) {
                vec3 hv = normalize(L - rd);
                float ex = 260.0 + 500.0 * vnoise(n * 60.0);
                float F = 0.02 + 0.98 * pow(1.0 - max(dot(-rd, hv), 0.0), 5.0);
                surf += sunCol() * Ts * shadow * water * F * (ex + 8.0) / 25.13 * pow(max(dot(n, hv), 0.0), ex) * ndl0;
            }
            surf += planetCityLights(n) * (1.0 - smoothstep(-0.15, 0.1, ndl0));
            // impact glow and propagating cracks
            if (te > 0.0) {
                float ca = dot(n, impN);
                float spot = smoothstep(1.0 - 0.0004 - te * te * 0.02, 1.0, ca);
                surf += magmaCol(1.3) * spot * 4.0;
                float reach = U.ev3.y;    // 0..1 crack front (as dot product range)
                if (ca > 1.0 - reach * 2.0) {
                    float b1 = -2.0; float b2 = -2.0;
                    int nfr = int(U.misc.y);
                    for (int i = 0; i < 64; i++) {
                        if (i >= nfr) break;
                        float dd = dot(n, xyz(U.frag[i]));
                        if (dd > b1) { b2 = b1; b1 = dd; } else if (dd > b2) { b2 = dd; }
                    }
                    float ee = (b1 - b2) + (vnoise(n * 60.0) - 0.5) * 0.01;
                    float cr = 1.0 - smoothstep(0.0, 0.006 + 0.01 * reach, ee);
                    surf += magmaCol(1.0) * cr * 2.5 * smoothstep(1.0 - reach * 2.0, 1.0 - reach * 2.0 + 0.2, ca);
                }
                surf += magmaCol(0.9) * U.ev3.z * 0.15 * pow(max(ca, 0.0), 3.0);
            }
        }
        // cloud layer, intersected on its own sphere (parallax at the limb,
        // clouds standing above the horizon)
        float cAlpha = 0.0;
        vec3 cCol = vec3(0.0);
        float tC = hc.x;
        if (tC > 0.0 && tC < tmax) {
            vec3 Pc = ro + rd * tC;
            vec3 nc = normalize(Pc - PC);
            int oc = planetOct(fpkm, 5.5);
            float cl = planetClouds(nc, oc);
            if (cl > 0.003) {
                // self-shadowing: denser cloud towards the sun darkens this side
                vec3 Lt = normalize(L - nc * dot(L, nc));
                float cs = planetClouds(normalize(nc + Lt * 0.004), oc);
                float self = clamp(0.8 - 1.2 * (cs - cl), 0.35, 1.0);
                vec3 Tc = sunTrans(Pc, atmA);
                float ndc = max(dot(nc, L), 0.0);
                float wrap = clamp((dot(nc, L) + 0.08) / 1.08, 0.0, 1.0);
                cCol = vec3(0.78, 0.79, 0.82) * PALB * (sunCol() * Tc * wrap * self + vec3(0.02, 0.03, 0.05) * U.sunDir.w * clamp(ndc + 0.25, 0.0, 1.0));
                // grazing view thickens thin cloud
                float mu = abs(dot(nc, rd));
                cAlpha = clamp(cl * (1.0 + 0.6 * (1.0 - mu)), 0.0, 1.0);
                if (!ground) tSurf = tC;
            }
        }
        if (ground || cAlpha > 0.0) {
            vec3 body = ground ? mix(surf, cCol, cAlpha) : cCol;
            float tEnd = ground ? tSurf : tC;
            vec3 tr;
            vec3 ins = atmScatter(ro, rd, tEnd, atmA, tr);
            col = body * tr + ins;
            if (ground) tHit = tSurf;
            else {
                // cloud above the horizon in front of space: blend over the sky
                vec3 tr2;
                vec3 sky = atmScatter(ro, rd, 1e12, atmA, tr2);
                col = mix(sky, col, cAlpha);
                if (cAlpha > 0.5) tHit = tC;
            }
        } else {
            vec3 tr;
            col = atmScatter(ro, rd, 1e12, atmA, tr);
        }
        return vec4(col, tHit);
    }

    // broken planet: march the fragment field
    float maxR = 1.0;
    int nf = int(U.misc.y);
    for (int i = 0; i < 64; i++) { if (i >= nf) break; maxR = max(maxR, length(xyz(U.fragB[i])) + U.fragB[i].w); }
    vec2 hs = raySphere(ro, rd, PC, PR * maxR);
    if (hs.y > 0.0) {
        float t = max(hs.x, 0.0);
        float tEnd = min(hs.y, tmax);
        vec3 q = vec3(0.0); int fid = 0;
        bool hit = false;
        for (int i = 0; i < 240; i++) {
            if (t > tEnd) break;
            vec3 x = (ro + rd * t - PC) / PR;
            float d = sdPlanetFrag(x, q, fid) * PR;
            float fp = max(t * U.res.w, 0.5);
            if (d < fp * 0.6) { hit = true; break; }
            t += max(d * 0.8, fp * 0.3);
        }
        if (hit) {
            tHit = t;
            vec3 x = (ro + rd * t - PC) / PR;
            float e = max(t * U.res.w / PR, 0.0005);
            vec3 qq; int ff;
            float d0 = sdPlanetFrag(x, qq, ff);
            vec3 nrm = normalize(vec3(sdPlanetFrag(x + vec3(e, 0.0, 0.0), qq, ff) - d0,
                                      sdPlanetFrag(x + vec3(0.0, e, 0.0), qq, ff) - d0,
                                      sdPlanetFrag(x + vec3(0.0, 0.0, e), qq, ff) - d0));
            float lq = length(q);
            float ndl = max(dot(nrm, L), 0.0);
            // light from the fireball at the centre, plus a warm fill scattered by the ejecta
            float rx = length(x);
            vec3 toC = -x / max(rx, 1e-3);
            float fireI = U.ev2.w;
            vec3 fireLit = vec3(1.0, 0.45, 0.15) * fireI * (1.4 * max(dot(nrm, toC), 0.0) / (1.0 + 1.5 * rx * rx) + 0.12);
            if (lq > 0.985) {
                float spec = 0.0;
                vec3 alb = planetSurface(normalize(q), L, 0.0, spec) * 0.55;
                col = alb * (sunCol() * ndl + fireLit * 0.6) + vec3(0.012, 0.009, 0.008) * (0.5 + fireI);
                col += planetCityLights(normalize(q)) * (1.0 - smoothstep(-0.15, 0.1, dot(nrm, L))) * max(1.0 - tb * 0.2, 0.0);
                // impact spot and the heated hemisphere fade out after the breakup instead of switching off
                float ca = dot(normalize(q), impN);
                float teB = U.ev2.x - U.ev.w;   // spot size frozen at the breakup
                float spot = smoothstep(1.0 - 0.0004 - teB * teB * 0.02, 1.0, ca);
                col += (magmaCol(1.3) * spot * 4.0 + magmaCol(0.9) * U.ev3.z * 0.15 * pow(max(ca, 0.0), 3.0)) * exp(-tb / 0.7);
                // glowing rims along the break lines and burning surface
                vec4 nb = U.fragNb[fid];
                vec3 si = xyz(U.frag[fid]);
                float ce = -1e9;
                ce = cellPlanes(q, si, nb.x, ce); ce = cellPlanes(q, si, nb.y, ce);
                ce = cellPlanes(q, si, nb.z, ce); ce = cellPlanes(q, si, nb.w, ce);
                float rim = 1.0 - smoothstep(0.0, 0.035 + 0.03 * vnoise(q * 20.0), -ce);
                float burn = smoothstep(0.55, 0.8, fbm(q * 8.0, 3));
                col += magmaCol((rim * 0.9 + burn * 0.45) * U.ev3.z);
            } else {
                // freshly exposed interior: crust strata, mantle glowing with depth and along veins
                float depth = 1.0 - lq;
                float strata = vnoise(vec3(lq * 60.0, float(fid), 0.0));
                float veins = vnoise(q * 14.0) * 0.6 + vnoise(q * 37.0) * 0.4;
                vec3 rock = mix(vec3(0.07, 0.06, 0.055), vec3(0.13, 0.11, 0.09), strata * 0.6 + veins * 0.4);
                col = rock * (sunCol() * ndl + fireLit + vec3(0.02, 0.022, 0.03));
                float vein = smoothstep(0.6, 0.74, veins);
                // cooled crust floating on the melt: dark plates, bright seams between them
                float plates = fbm(q * 9.0 + vec3(float(fid) * 3.1), 3);
                float seam = 1.0 - smoothstep(0.02, 0.09, abs(plates - 0.5));
                float crustCool = smoothstep(0.35, 0.65, vnoise(q * 3.0 + vec3(float(fid))));
                float deep = smoothstep(0.06, 0.55, depth);
                float heat = (deep * (0.25 + 0.6 * seam + 0.35 * (1.0 - crustCool)) + vein * smoothstep(0.02, 0.1, depth) * 0.8) * U.ev3.z;
                heat *= 0.8 + 0.4 * vnoise(q * 23.0);
                col += magmaCol(heat * 0.9);
            }
        }
    }
    {
        vec3 tr;
        vec3 ins = atmScatter(ro, rd, tHit > 0.0 ? tHit : 1e12, atmA, tr);
        col = (tHit > 0.0 ? col * tr : col) + ins;
    }
    return vec4(col, tHit);
}

// ------------------------------------------------------------------ energy effects
float segRayDist(vec3 ro, vec3 rd, vec3 a, vec3 b, float tmax, OUT(float) tr) {
    vec3 ba = b - a;
    vec3 w0 = ro - a;
    float bb = dot(rd, ba); float cc = dot(ba, ba);
    float dd = dot(rd, w0); float ee = dot(ba, w0);
    float den = cc - bb * bb;
    float s = den > 1e-6 ? clamp((ee - bb * dd) / den, 0.0, 1.0) : 0.0;
    float t = clamp(dot(a + ba * s - ro, rd), 0.0, tmax);
    s = clamp(dot(ro + rd * t - a, ba) / cc, 0.0, 1.0);
    t = clamp(dot(a + ba * s - ro, rd), 0.0, tmax);
    tr = t;
    return length(ro + rd * t - a - ba * s);
}

vec3 beamGlow(vec3 ro, vec3 rd, float tmax, float wid, vec3 a, vec3 b, float inten) {
    float tr;
    float dist = segRayDist(ro, rd, a, b, tmax, tr);
    float fp = max(tr * U.res.w, 1e-4);
    float we = max(wid, fp * 0.8);
    float k = inten * sqrt(wid / we);
    float core = exp(-(dist * dist) / (we * we));
    float halo = exp(-dist / (we * 6.0)) * 0.10 + exp(-dist / (we * 30.0)) * 0.008;
    return vec3(0.75, 0.62, 1.0) * k * halo + vec3(0.92, 0.9, 1.0) * k * core * 3.0;
}

vec3 pointGlow(vec3 ro, vec3 rd, float tmax, vec3 c, float rad, float inten, vec3 colr) {
    float t = dot(c - ro, rd);
    if (t < 0.0) return vec3(0.0);
    if (t > tmax + rad) inten *= exp(-(t - tmax) / rad);
    float dist = length(ro + rd * t - c);
    float fp = max(t * U.res.w, 1e-4);
    float re = max(rad, fp);
    return colr * inten * (rad / re) * (exp(-(dist * dist) / (re * re)) * 2.0 + exp(-dist / (re * 3.0)) * 0.06);
}

vec3 weaponFX(vec3 ro, vec3 rd, float tmax) {
    float time = U.res.z;
    float tc = time - U.ev.x;   // charge
    float tv = time - U.ev.y;   // converge
    float tf = time - U.ev.z;   // fire
    float fade = U.ev3.w;
    vec3 col = vec3(0.0);
    if (tc < 0.0 || fade <= 0.0) return col;
    vec3 F = vec3(0.0, 112.0, 0.0);
    float charge = smoothstep(0.0, U.ev.y - U.ev.x, tc);
    for (int k = 0; k < 6; k++) {
        float a = PI / 6.0 + float(k) * PI / 3.0;
        vec3 dirH = vec3(cos(a), 0.0, sin(a));
        vec3 T = dirH * 13.1 + vec3(0.0, 92.9, 0.0);
        float flick = 0.8 + 0.2 * sin(time * 37.0 + float(k) * 2.1);
        col += pointGlow(ro, rd, tmax, T, 0.35, charge * charge * 3.0 * flick * fade, vec3(0.7, 0.6, 1.0));
        if (tv > 0.0) {
            float grow = clamp(tv / 1.4, 0.0, 1.0);
            vec3 E = T + (F - T) * grow;
            col += beamGlow(ro, rd, tmax, 0.22, T, E, 2.0 * fade * (0.85 + 0.15 * flick));
        }
    }
    // bore core glow during charge
    col += pointGlow(ro, rd, tmax, vec3(0.0, SR - 5.0, 0.0), 2.5, charge * 1.5 * fade, vec3(0.55, 0.5, 1.0));
    if (tv > 1.0) {
        float fs = smoothstep(1.0, 2.0, tv);
        col += pointGlow(ro, rd, tmax, F, 1.2, fs * 10.0 * fade * (tf > 0.0 ? 1.6 : 1.0), vec3(0.85, 0.8, 1.0));
    }
    if (tf > 0.0) {
        vec3 I = vec3(0.0, PLY - PR, 0.0);
        float front = clamp(tf / (U.ev.w - U.ev.z), 0.0, 1.0);
        vec3 E = F + (I - F) * front;
        col += beamGlow(ro, rd, tmax, 1.1, F, E, 4.0 * fade);
        // bright head of the pulse
        col += pointGlow(ro, rd, tmax, E, 6.0, 6.0 * fade * (1.0 - smoothstep(0.98, 1.0, front) * 0.5), vec3(0.9, 0.85, 1.0));
    }
    return col;
}

// Volumetric fireball and ejecta: emission from the hot core, dust in radial jets that
// is lit by the sun and by the fire and absorbs what lies behind it.
// Returns premultiplied colour (rgb) and transmittance (w).
vec4 explosionVolume(vec3 ro, vec3 rd, float tmax, float jit) {
    float tb = U.res.z - U.ev2.x;
    if (tb <= 0.0) return vec4(0.0, 0.0, 0.0, 1.0);
    vec3 PC = vec3(0.0, PLY, 0.0);
    int nf = int(U.misc.y);
    float maxD = 0.0;
    for (int i = 0; i < 64; i++) { if (i >= nf) break; maxD = max(maxD, U.frag[i].w); }
    float shellOut = 1.1 + maxD * 1.1;
    vec2 hs = raySphere(ro, rd, PC, PR * shellOut);
    if (hs.y <= 0.0) return vec4(0.0, 0.0, 0.0, 1.0);
    float t0 = max(hs.x, 0.0);
    float t1 = min(hs.y, tmax);
    if (t1 <= t0) return vec4(0.0, 0.0, 0.0, 1.0);
    float fireR = max(U.ev2.y, 0.05);
    float fireI = U.ev2.w;
    vec3 L = xyz(U.sunDir);
    float dustAmt = smoothstep(0.0, 2.5, tb) * (0.35 + 0.65 * exp(-tb / 45.0));
    float hotAmt = exp(-tb / 7.0);
    vec3 acc = vec3(0.0);
    float T = 1.0;
    float dt = (t1 - t0) / 48.0;
    float dtP = dt / PR;
    for (int i = 0; i < 48; i++) {
        float t = t0 + (float(i) + jit) * dt;
        vec3 x = (ro + rd * t - PC) / PR;
        float r = length(x);
        vec3 dn = x / max(r, 1e-4);
        // fire core
        float fn = fbm(x * 4.5 + vec3(0.0, -tb * 0.06, tb * 0.03), 4);
        float rr = r / fireR;
        // filaments: thresholded turbulence, a smooth glow only in the young, dense core
        float fil = smoothstep(0.5, 0.72, fn);
        float fire = fireI * exp(-rr * rr * 1.6) * (fil * 2.2 + 0.25 * exp(-tb / 3.0));
        vec3 fcol = mix(vec3(1.0, 0.32, 0.07), vec3(1.0, 0.78, 0.5), exp(-rr * rr * 3.0));
        acc += T * fcol * fire * dtP * 1.4;
        // ejecta dust: radial jets (noise mostly on direction, slowly on radius)
        float jets = fbm(dn * 6.5 + vec3(r * 0.35), 4);
        float shell = smoothstep(0.55, 0.95, r) * (1.0 - smoothstep(shellOut * 0.72, shellOut, r));
        float rho = shell * smoothstep(0.52, 0.8, jets) * smoothstep(0.3, 0.72, fbm(x * 7.0 + vec3(tb * 0.01), 3)) * dustAmt;
        if (rho > 0.001) {
            float a = 1.0 - exp(-rho * 2.6 * dtP);
            float sunLit = 0.25 + 0.75 * max(dot(dn, L), 0.0);
            vec3 fireLight = vec3(1.0, 0.45, 0.15) * fireI * 0.9 / (1.0 + 2.5 * r * r);
            vec3 dcol = vec3(0.30, 0.27, 0.24) * sunCol() * 0.22 * sunLit + vec3(0.55, 0.5, 0.45) * fireLight * 0.5;
            dcol += vec3(1.0, 0.35, 0.08) * hotAmt * 1.2 * smoothstep(0.62, 0.8, jets);
            acc += T * a * dcol;
            T *= 1.0 - a;
            if (T < 0.01) break;
        }
    }
    return vec4(acc, T);
}

vec3 explosionFX(vec3 ro, vec3 rd, float tmax) {
    float te = U.res.z - U.ev.w;
    vec3 col = vec3(0.0);
    if (te < 0.0) return col;
    vec3 PC = vec3(0.0, PLY, 0.0);
    vec3 I = vec3(0.0, PLY - PR, 0.0);
    // impact flash
    float fl = exp(-te * 1.6) * 12.0;
    col += pointGlow(ro, rd, tmax, I, 60.0 + te * 120.0, fl, vec3(1.0, 0.85, 0.7));
    // expanding shock shell (limb brightened sphere, not a flat ring)
    float sr = U.ev2.z * PR;
    if (sr > 1.0) {
        vec3 oc = PC - ro;
        float tcen = dot(oc, rd);
        float h = length(oc - rd * tcen);
        if (h < sr * 1.1 && tcen > 0.0) {
            float hh = min(h, sr);
            float th = sqrt(sr * sr - hh * hh);
            float tNear = tcen - th;
            float vis = tNear < tmax ? 1.0 : 0.5;
            // brightest just inside the rim, soft fall-off outside it
            float limb = h < sr ? pow(h / sr, 6.0) * smoothstep(sr, sr * 0.97, h) : 0.0;
            limb += exp(-abs(h - sr * 0.985) / (sr * 0.025)) * 0.5;
            float noise = 0.6 + 0.8 * fbm(normalize(ro + rd * tNear - PC) * 6.0 + vec3(te * 0.2), 3);
            col += vec3(0.7, 0.75, 1.0) * limb * noise * exp(-te * 0.25) * 0.06 * vis;
        }
    }
    return col;
}

// ------------------------------------------------------------------ station shading
float softShadow(vec3 ro, vec3 rd, float tmin, float tmax, float fp0) {
    float res = 1.0;
    float t = tmin;
    SInfo dummy;
    // hero ships along the shadow ray (they cast shadows on the hull)
    float keepShip = gShipRay;
    float tShipEnd = 0.0;
    int nsh = int(U.misc.x);
    for (int i = 0; i < 16; i++) {
        if (i >= nsh) break;
        vec2 hs = raySphere(ro, rd, xyz(U.shipPos[i]), U.shipPos[i].w * 0.62);
        if (hs.y > 0.0) tShipEnd = max(tShipEnd, hs.y);
    }
    gShipRay = tShipEnd > 0.0 ? 1.0 : 0.0;
    for (int i = 0; i < 48; i++) {
        vec3 p = ro + rd * t;
        // above the hull relief (or outside the bounds) and heading outwards:
        // nothing left to hit. Stops the bounding proxies from acting as occluders.
        float pr = length(p);
        if (dot(p, rd) > 0.0 && t > tShipEnd && (pr > BOUND_R || (pr > SR + CAPH + 0.05 && p.y < 50.0))) break;
        float h = sdScene(p, fp0 + t * U.res.w * 0.5, false, dummy);
        res = min(res, 10.0 * h / t);
        if (res < 0.02) { res = 0.0; break; }
        t += clamp(h, fp0 * 0.5, tmax * 0.1);
        if (t > tmax) break;
    }
    gShipRay = keepShip;
    return clamp(res, 0.0, 1.0);
}

float windowMask(float u, float v, float fp, float frac, uint seed) {
    float pu = 0.0042; float pv = 0.0036;
    float cu = floor(u / pu); float cv = floor(v / pv);
    float lu = u / pu - cu; float lv = v / pv - cv;
    float lit = u01(hash3i(int(cu), int(cv), int(seed))) < frac ? 1.0 : 0.0;
    float shape = step(0.2, lu) * step(lu, 0.8) * step(0.3, lv) * step(lv, 0.7);
    float pat = lit * shape;
    float avg = frac * 0.24;
    return mix(pat, avg, smoothstep(pu * 0.4, pu * 1.6, fp));
}

// ------------------------------------------------------------------ trench light transport
// The trench is treated as an infinitely long box in its cross-section
// (o.x = z across the trench, o.y = height relative to the rim; walls at
// z = +-TR_HW, floor at y = -TR_D). Diffuse transfer between its faces uses
// exact 2D view factors (differential area to infinite strip); greeble-scale
// occlusion comes from the AO and from one wide cone trace towards the
// dominant light. Strips, floor beacons and ship engines are evaluated
// analytically as line and point lights (all of them, no sampling noise).
KCONST float TW_ALB = 0.16;      // effective albedo of the greebled walls (incl. self-shadowing)
KCONST float TF_ALB = 0.10;      // trench floor
KCONST float TWIN_L = 0.035;     // average window radiance of the walls
KCONST float TSTRIP_K = 0.05;    // light strips as line lights
KCONST float TBEACON_K = 0.0016; // floor beacon pulses as point lights
KCONST float TENGINE_K = 0.14;   // traffic engines as point lights (times ship length)

// view factor from a receiver at o (unit normal nc) to the segment a-b,
// clipped to the receiver's hemisphere
float vfSeg(vec2 o, vec2 nc, vec2 a, vec2 b) {
    vec2 va = a - o; vec2 vb = b - o;
    float da = dot(nc, va); float db = dot(nc, vb);
    if (da <= 1e-6 && db <= 1e-6) return 0.0;
    if (da < 1e-6) va = va + (vb - va) * ((1e-6 - da) / (db - da));
    else if (db < 1e-6) vb = vb + (va - vb) * ((1e-6 - db) / (da - db));
    float sa = (nc.x * va.y - nc.y * va.x) / length(va);
    float sb = (nc.x * vb.y - nc.y * vb.x) / length(vb);
    return 0.5 * abs(sb - sa);
}

// sun-lit parts of the trench box for the sun direction s in the cross-section
// x: lit wall (-1 at z=-W, +1 at z=+W, 0 none), y: lowest lit height on it,
// z..w: lit interval of the floor
vec4 trenchSunBands(vec2 s) {
    vec4 sb = vec4(0.0, 0.0, 0.0, 0.0);
    if (s.y <= 0.01) return sb;
    float ax = abs(s.x);
    float side = s.x > 0.0 ? -1.0 : 1.0;
    float yb = -2.0 * TR_HW * s.y / max(ax, 1e-5);
    sb.x = side; sb.y = max(yb, -TR_D);
    if (yb < -TR_D) {
        float zl = TR_HW - TR_D * ax / s.y;
        sb.z = side < 0.0 ? -TR_HW : -zl;
        sb.w = side < 0.0 ? zl : TR_HW;
    }
    return sb;
}

// radiance leaving a trench face as seen by a mirror-like reflection
// face: 0 wall at z=-W, 1 wall at z=+W, 2 floor; c: coordinate on the face
// (height for walls, z for the floor); blur: reflection footprint [km]
vec3 trenchFaceRad(int face, float c, float blur, vec4 sb, vec2 s, float time) {
    vec3 sunI = sunCol();
    vec3 Lr = vec3(0.0);
    if (face < 2) {
        float side = face == 0 ? -1.0 : 1.0;
        Lr += vec3(1.0, 0.8, 0.6) * TWIN_L;
        if (sb.x == side && c > sb.y) Lr += sunI * (TW_ALB * abs(s.x) / PI);
        for (int i = 0; i < 4; i++) {
            float vs = -0.10 - 0.3 * float(i);
            float sg = 0.0012 + blur;
            Lr += vec3(1.0, 0.78, 0.5) * 1.36 * min(1.0, 0.003 / sg) * exp(-0.5 * (c - vs) * (c - vs) / (sg * sg));
        }
    } else {
        if (c > sb.z && c < sb.w) Lr += sunI * (TF_ALB * s.y / PI);
        float sg = 0.004 + blur;
        float e = abs(abs(c) - (TR_HW - 0.02));
        Lr += vec3(1.0, 0.25, 0.12) * 0.5 * min(1.0, 0.008 / sg) * exp(-0.5 * e * e / (sg * sg));
    }
    return Lr;
}

// diffuse irradiance inside the trench from everything but the direct sun and sky
// o: receiver in the cross-section, n: normal, u: distance along the trench
vec3 trenchIrradiance(vec3 n, vec3 eU, vec3 eZ, vec3 rad, vec2 o, float u, float time,
                      vec4 sb, vec2 s, OUT(float) skyVF, OUT(vec3) domDir) {
    float W = TR_HW; float D = TR_D;
    vec3 E = vec3(0.0);
    domDir = vec3(0.0);
    vec2 nc = vec2(dot(n, eZ), dot(n, rad));
    float nl = length(nc);
    vec2 nn = nl > 1e-3 ? nc / nl : vec2(0.0, 1.0);
    float fSkyUp = vfSeg(o, vec2(0.0, 1.0), vec2(-W, 0.0), vec2(W, 0.0));
    skyVF = mix(fSkyUp * 0.5, vfSeg(o, nn, vec2(-W, 0.0), vec2(W, 0.0)), nl);
    vec3 sunI = sunCol();
    // diffuse bounce from the sun-lit wall band and floor patch
    if (sb.x != 0.0) {
        float wz = sb.x * W;
        float f = vfSeg(o, nn, vec2(wz, sb.y), vec2(wz, 0.0)) * nl;
        vec3 e = sunI * (TW_ALB * abs(s.x) * f);
        E += e;
        vec2 dc = vec2(wz, 0.5 * sb.y) - o;
        domDir += normalize(eZ * dc.x + rad * dc.y) * dot(e, vec3(0.3, 0.5, 0.2));
    }
    if (sb.w > sb.z) {
        float f = vfSeg(o, nn, vec2(sb.z, -D), vec2(sb.w, -D)) * nl;
        vec3 e = sunI * (TF_ALB * s.y * f);
        E += e;
        vec2 dc = vec2(0.5 * (sb.z + sb.w), -D) - o;
        domDir += normalize(eZ * dc.x + rad * dc.y) * dot(e, vec3(0.3, 0.5, 0.2));
    }
    // window glow of both walls
    float fw = (vfSeg(o, nn, vec2(-W, -D), vec2(-W, 0.0)) + vfSeg(o, nn, vec2(W, -D), vec2(W, 0.0))) * nl;
    E += vec3(1.0, 0.8, 0.6) * (TWIN_L * PI * fw);
    // light strips: line lights along both walls
    for (int w = 0; w < 2; w++) {
        float side = w == 0 ? -1.0 : 1.0;
        for (int i = 0; i < 4; i++) {
            vec2 v = vec2(side * (W - 0.045), -0.10 - 0.3 * float(i)) - o;
            float r = length(v);
            vec2 vd = v / max(r, 1e-5);
            float cr = max(dot(nc, vd), 0.0);
            float ce = 0.25 + 0.75 * max(-side * vd.x, 0.0);
            float e = TSTRIP_K * cr * ce / (r + 0.015);
            E += vec3(1.0, 0.78, 0.5) * e;
            domDir += normalize(eZ * v.x + rad * v.y) * e;
        }
    }
    // chasing floor beacons: the nearest pulses on both edges as point lights
    float m0 = floor(u / 0.12 - time * 1.8);
    for (int k = -2; k <= 2; k++) {
        float du = 0.12 * (m0 + float(k) + 0.04 + time * 1.8) - u;
        for (int w = 0; w < 2; w++) {
            float side = w == 0 ? -1.0 : 1.0;
            vec2 v2 = vec2(side * (W - 0.02), -D + 0.004) - o;
            vec3 v = eU * du + eZ * v2.x + rad * v2.y;
            float d2 = dot(v, v);
            vec3 l = v * (1.0 / sqrt(d2 + 1e-8));
            float e = TBEACON_K * max(dot(n, l), 0.0) * max(-dot(l, rad), 0.0) / (d2 + 0.0004);
            E += vec3(1.0, 0.25, 0.12) * e;
            domDir += l * e;
        }
    }
    // traffic engines
    if (U.misc.w < 0.5) {
        for (int j = 0; j < 7; j++) {
            uint h = hash3i(j, 77, 5);
            float laneZ = (u01(h) - 0.5) * 0.55;
            float laneV = -0.2 - 0.85 * u01(hashu(h + 1u));
            float dir = u01(hashu(h + 2u)) < 0.45 ? -1.0 : 1.0;
            float spd = (0.08 + 0.25 * u01(hashu(h + 3u))) * dir;
            float spacing = 1.2 + 2.5 * u01(hashu(h + 4u));
            float L = 0.035 + 0.12 * u01(hashu(h + 5u)) * u01(hashu(h + 6u));
            vec2 v2 = vec2(laneZ, laneV) - o;
            if (dot(v2, v2) > 1.0) continue;
            float uu = u - spd * time;
            float cell = floor(uu / spacing);
            for (int c = -1; c <= 1; c++) {
                float cc = cell + float(c);
                uint hc = hash3i(int(cc), j, 11);
                if (u01(hc) >= 0.75) continue;
                float uc = (cc + 0.5) * spacing + (u01(hashu(hc)) - 0.5) * (spacing - L * 1.5);
                float du = uc - dir * 0.47 * L - uu;
                vec3 v = eU * du + eZ * v2.x + rad * v2.y;
                float d2 = dot(v, v);
                if (d2 > 1.0) continue;
                vec3 l = v * (1.0 / sqrt(d2 + 1e-8));
                // the drive cone points backwards along the lane
                float aft = 0.35 + 0.65 * max(-dot(l, eU) * dir, 0.0);
                float e = TENGINE_K * L * max(dot(n, l), 0.0) * aft / (d2 + L * L * 0.25);
                E += vec3(0.55, 0.75, 1.0) * e;
                domDir += l * e;
            }
        }
    }
    return E;
}

// soft occlusion along a wide cone (area lights): k = tan of the cone half angle
float coneOcc(vec3 ro, vec3 rd, float tmax, float fp0, float k) {
    float res = 1.0;
    float t = fp0 * 3.0;
    SInfo dummy;
    for (int i = 0; i < 12; i++) {
        float h = sdScene(ro + rd * t, max(fp0, t * k * 0.25), false, dummy);
        res = min(res, h / (k * t));
        if (res < 0.02) return 0.0;
        t += max(h, t * 0.25 + fp0);
        if (t > tmax) break;
    }
    return smoothstep(0.0, 1.0, clamp(res, 0.0, 1.0));
}

// ------------------------------------------------------------------ hero ship light
// ship frame of slot i
void heroFrame(int i, OUT(vec3) c, OUT(vec3) f, OUT(vec3) up, OUT(vec3) rt) {
    c = xyz(U.shipPos[i]); f = xyz(U.shipDir[i]); up = xyz(U.shipUp[i]);
    rt = cross(f, up);
}

// light thrown by the drives of all hero ships (except slot self) onto a
// surface point: a point light a little behind each exit plane
KCONST float HENGINE_K = 0.6;
vec3 heroEngineLight(vec3 p, vec3 n, int self) {
    vec3 E = vec3(0.0);
    int ns = int(U.misc.x);
    for (int i = 0; i < 16; i++) {
        if (i >= ns) break;
        if (i == self) continue;
        float thr = U.shipUp[i].w;
        if (thr < 0.01) continue;
        float L = U.shipPos[i].w;
        vec3 c; vec3 f; vec3 up; vec3 rt;
        heroFrame(i, c, f, up, rt);
        float xe; float plen; int nN; float ringR; float rn; vec3 pcol;
        heroDrive(U.shipDir[i].w, xe, plen, nN, ringR, rn, pcol);
        vec3 e = c + f * ((xe - 0.25 * plen) * L);
        vec3 v = e - p;
        float d2 = dot(v, v);
        float R = 14.0 * L;
        if (d2 > R * R) continue;
        float dl = sqrt(d2);
        float fall = 1.0 - smoothstep(0.6 * R, R, dl);
        E += pcol * (HENGINE_K * thr * L * L * max(dot(n, v / max(dl, 1e-6)), 0.0) / (d2 + 0.25 * L * L) * fall);
    }
    return E;
}


vec3 shadeStation(vec3 p, vec3 rd, float t, float fp, SInfo info, vec3 n) {
    vec3 L = xyz(U.sunDir);
    vec3 rad = normalize(p);
    float time = U.res.z;
    float mat = info.mat;
    float hv = info.hv;
    // albedo
    vec3 alb = vec3(0.25, 0.255, 0.265) * (0.7 + 0.6 * hv);
    float tone = vnoise(p * 0.7) * 0.6 + vnoise(p * 23.0) * 0.4;
    alb *= 0.8 + 0.4 * tone;
    {
        // macro tone: 3 km and 11 km panel fields, readable from orbit
        float r0 = length(p);
        float la = asin(clamp(p.y / r0, -1.0, 1.0)); float lo = atan(p.z, p.x);
        float a3 = lo * SR * max(cos(la), 0.05); float b3 = la * SR;
        float t3 = u01(hash3i(int(floor(a3 / 3.3)), int(floor(b3 / 3.3)), 71));
        float t11 = u01(hash3i(int(floor(a3 / 11.0 + 0.5)), int(floor(b3 / 11.0 + 0.3)), 72));
        float macro = 0.7 + 0.45 * t3 * t3 + 0.25 * (t11 - 0.5);
        if (t11 > 0.88) macro *= 0.7;
        alb *= macro;
    }
    if (hv > 0.88 && mat < 0.5) alb = mix(alb, vec3(0.42, 0.30, 0.20), 0.6);    // rust-red plates
    if (hv < 0.06 && mat < 0.5) alb *= 0.45;                                    // dark panels
    if (mat > 1.5 && mat < 2.5) alb *= 0.6;                                     // trench floor
    if (mat > 2.5 && mat < 3.5) alb = vec3(0.22, 0.22, 0.25) * (0.8 + 0.4 * tone);
    if (mat > 3.5 && mat < 4.5) alb = info.aux > 0.5 ? vec3(0.45, 0.36, 0.22) : vec3(0.52, 0.53, 0.56);
    if (mat > 5.5) alb = vec3(0.12, 0.12, 0.14);
    if (mat > 6.5) {   // drive well floor: glowing ring nozzles
        float rr = length(vec2(p.x, p.z));
        float ring = 1.0 - smoothstep(0.08, 0.25, abs(fract(rr / 1.2) - 0.5));
        return vec3(0.35, 0.55, 1.0) * (0.6 + ring * 2.5) + alb * 0.0;
    }
    // panel lines at the octave that matches the footprint (filtered)
    float r = length(p);
    float lat = asin(clamp(p.y / r, -1.0, 1.0));
    float lon = atan(p.z, p.x);
    float lineAcc = 0.0;
    float ps = 0.032;
    for (int k = 0; k < 5; k++) {
        float wdt = ps * 0.04;
        float cover = wdt / ps;
        float a = lon * SR * cos(lat) / ps; float b = lat * SR / ps; float c = (r - SR) / ps;
        float m = min(min(abs(fract(a) - 0.5), abs(fract(b) - 0.5)), abs(fract(c) - 0.5));
        float line = 1.0 - smoothstep(0.5 - cover, 0.5 - cover * 0.3, m);
        float filt = smoothstep(wdt * 0.5, wdt * 3.0, fp);
        lineAcc = max(lineAcc, mix(line, cover * 2.0, filt));
        ps *= 0.42;
    }
    float aux = info.aux;
    bool hull = mat < 0.5;
    if (hull && abs(aux - 8.0) < 0.5) alb = vec3(0.10, 0.09, 0.085) * (0.8 + 0.4 * tone) * (0.7 + 0.3 * smoothstep(0.2, 0.8, fract((r - SR) / 0.03)));   // sooty chimney
    if (hull && abs(aux - 2.0) < 0.5) alb = vec3(0.13, 0.14, 0.16) * (0.85 + 0.3 * tone) * (1.0 - 0.25 * lineAcc);   // domes: dark plating
    else alb *= 1.0 - 0.35 * lineAcc;
    // district character: tint, window share and colour, glow from afar
    float dBorder; float dAlong;
    int dtr = districtAt(lon, lat * SR, cos(lat), dBorder, dAlong);
    if (dBorder < DIST_CW) dtr = 0;
    vec3 winCol = vec3(1.0, 0.86, 0.62);
    float winMul = 1.0;
    vec3 glowCol = vec3(1.0, 0.68, 0.38);
    float glowMul = 1.0;
    if (hull) {
        if (dtr == 1) { alb *= vec3(1.06, 1.04, 1.0); winMul = 1.8; glowMul = 1.9; }
        if (dtr == 2) { alb *= vec3(0.86, 0.77, 0.66); winMul = 0.35; winCol = vec3(1.0, 0.55, 0.22); glowCol = vec3(1.0, 0.45, 0.15); }
        if (dtr == 3) { alb *= vec3(0.84, 0.87, 0.94); winMul = 0.25; glowMul = 0.35; }
        if (dtr == 4) { alb *= vec3(0.92, 0.95, 1.02); winMul = 0.9; winCol = vec3(0.8, 0.9, 1.0); glowCol = vec3(0.75, 0.85, 1.0); glowMul = 1.4; }
    }

    // lighting
    float ndl = dot(n, L);
    float sh = 0.0;
    if (ndl > 0.0) sh = softShadow(p + n * fp * 2.0, L, fp * 2.0, 40.0, fp);
    // ambient occlusion
    float ao = 1.0;
    SInfo dummy;
    float aoS = 0.0;
    for (int i = 1; i <= 3; i++) {
        float hh = fp * 2.0 * pow(4.0, float(i));
        float dd = sdScene(p + n * hh, fp, false, dummy);
        aoS += max(hh - dd, 0.0) / hh * (1.0 / float(i));
    }
    ao = clamp(1.0 - aoS * 0.55, 0.15, 1.0);

    // trench: cross-section frame, sky view factor, metal panels
    float tz = lat * SR;
    float y = r - SR;
    bool inTrench = abs(tz) < TR_HW + 0.05 && y < 0.05;
    float skyVF = 1.0;
    vec3 trE = vec3(0.0);
    vec3 domDir = vec3(0.0);
    vec3 eU = vec3(-sin(lon), 0.0, cos(lon));
    vec3 eZ = vec3(-sin(lat) * cos(lon), cos(lat), -sin(lat) * sin(lon));
    vec2 sCS = vec2(dot(L, eZ), dot(L, rad));
    vec4 sb = trenchSunBands(sCS);
    vec2 oCS = vec2(clamp(tz, -TR_HW + 0.002, TR_HW - 0.002), min(y, -0.002));
    // polished panels (walls, floor, bridges): mirror the trench lights
    float metal = 0.0;
    if (inTrench && (mat < 2.5 || (mat > 4.5 && mat < 5.5))) {
        float mh = fract(hv * 7.31 + 0.17);
        metal = smoothstep(0.62, 0.66, mh) * (1.0 - smoothstep(0.86, 0.9, mh));
        if (mat > 1.5 && mat < 2.5) metal = max(metal, 0.35);
        alb *= 1.0 - 0.45 * metal;
    }
    if (inTrench) {
        trE = trenchIrradiance(n, eU, eZ, rad, oCS, lon * SR, time, sb, sCS, skyVF, domDir);
        // larger-scale occlusion than the footprint AO reaches (10 m .. 80 m)
        for (int i = 0; i < 2; i++) {
            float hh = i == 0 ? 0.012 : 0.05;
            if (hh < fp * 20.0) continue;
            float dd = sdScene(p + n * hh, fp, false, dummy);
            ao *= clamp(0.55 + 0.45 * dd / hh, 0.35, 1.0);
        }
    }

    vec3 col = vec3(0.0);
    vec3 hvec = normalize(L - rd);
    float spec = pow(max(dot(n, hvec), 0.0), 40.0) * 0.25;
    col += sunCol() * (alb * max(ndl, 0.0) + vec3(spec)) * sh;
    // planet shine from +Y and fill from space
    vec3 pDir = normalize(vec3(0.0, PLY, 0.0) - p);
    float te = time - U.ev.w;
    vec3 pshine = vec3(0.04, 0.06, 0.10) * U.ev3.x + (te > 0.0 ? vec3(1.0, 0.5, 0.2) * (U.ev2.w * 0.06 + exp(-te * 1.5) * 0.6) : vec3(0.0));
    col += alb * pshine * max(dot(n, pDir) * 0.6 + 0.4, 0.0) * ao * skyVF;
    col += alb * vec3(0.010, 0.012, 0.018) * ao * skyVF;

    // drives of the hero ships light up hull and trench
    if (U.misc.x > 0.5) col += alb * heroEngineLight(p, n, -1) * ao;
    // trench practical lighting and inter-reflection
    if (inTrench) {
        float u = lon * SR;
        float dl = length(domDir);
        float occ = 1.0;
        if (dl > 1e-6) occ = coneOcc(p + n * fp * 2.0, domDir / dl, 0.3, fp, 0.45);
        col += alb * trE * ao * (0.2 + 0.8 * occ);
        // mirror reflection of the trench box, blurred by panel roughness
        if (metal > 0.01) {
            vec3 rr = reflect(rd, n);
            vec2 d2 = vec2(dot(rr, eZ), dot(rr, rad));
            float tw = d2.x > 1e-5 ? (TR_HW - oCS.x) / d2.x : (d2.x < -1e-5 ? (-TR_HW - oCS.x) / d2.x : 1e9);
            float tf = d2.y < -1e-5 ? (-TR_D - oCS.y) / d2.y : 1e9;
            float to = d2.y > 1e-5 ? -oCS.y / d2.y : 1e9;
            float rough = 0.015 + 0.06 * fract(hv * 17.3);
            vec3 Lr = vec3(0.004, 0.005, 0.008);
            float tt = min(tw, min(tf, to));
            float blur = rough * tt + fp;
            if (tt == tw) Lr = trenchFaceRad(d2.x > 0.0 ? 1 : 0, oCS.y + tt * d2.y, blur, sb, sCS, time);
            else if (tt == tf) Lr = trenchFaceRad(2, oCS.x + tt * d2.x, blur, sb, sCS, time);
            float cosv = max(dot(n, -rd), 0.0);
            float F0 = mat > 1.5 && mat < 2.5 && metal < 0.5 ? 0.06 : 0.5;
            float fr = F0 + (1.0 - F0) * pow(1.0 - cosv, 5.0);
            vec3 tint = mix(vec3(1.0), alb * 3.0, 0.5);
            col += Lr * tint * fr * metal * ao;
        }
        // strips themselves
        float isWall = 1.0 - abs(dot(n, rad));
        for (int i = 0; i < 4; i++) {
            float vs = -0.10 - 0.3 * float(i);
            float wdt = 0.0012;
            float s = 1.0 - smoothstep(wdt, wdt * 1.6, abs(y - vs));
            float sf = (1.0 - smoothstep(0.0, fp + wdt, abs(y - vs))) * min(wdt * 2.0 / fp, 1.0);
            s = mix(s, sf, smoothstep(wdt, wdt * 4.0, fp));
            float seg = step(0.15, fract(u / 0.06 + float(i) * 0.37));
            col += vec3(1.0, 0.78, 0.5) * s * seg * isWall * 1.6;
        }
        // running beacons on the floor edges, chasing along the trench
        if (y < -TR_D + 0.02) {
            float edge = abs(abs(tz) - (TR_HW - 0.02));
            float bp = fract(u / 0.12 - time * 1.8);
            float b = (1.0 - smoothstep(0.003, 0.006, edge)) * (1.0 - smoothstep(0.0, 0.08, bp));
            col += vec3(1.0, 0.25, 0.12) * b * 6.0;
        }
    }
    // aggregated city glow for distant views (stands in for sub-pixel windows)
    {
        float far = smoothstep(0.004, 0.05, fp);
        float dist = smoothstep(0.45, 0.8, vnoise(p * 0.35) * 0.6 + vnoise(p * 1.7) * 0.4);
        float sparkle = u01(hash3i(int(floor(p.x / 0.9)), int(floor(p.y / 0.9)), int(floor(p.z / 0.9))));
        float night = 1.0 - smoothstep(-0.1, 0.25, dot(rad, L));
        col += glowCol * glowMul * far * (dist * 0.035 + sparkle * sparkle * 0.02) * (0.4 + dist) * (0.02 + 0.98 * night);
    }
    // windows on vertical faces
    float vert = 1.0 - abs(dot(n, rad));
    if (mat < 2.5 || mat > 4.5) {
        vec3 tu = normalize(cross(rad, n) + vec3(1e-4, 0.0, 0.0));
        float wu = dot(p, tu);
        float frac = 0.08 + 0.35 * hv;
        if (mat > 0.5 && mat < 1.5) frac = 0.28;
        if (hull) frac = min(frac * winMul, 0.85);
        if (hull && (abs(aux - 2.0) < 0.5 || abs(aux - 3.0) < 0.5)) frac = 0.0;
        float wm = windowMask(wu, r, fp, frac, uint(int(hv * 1000.0)));
        col += winCol * wm * smoothstep(0.4, 0.8, vert) * 0.9;
        // sparse beacons on top faces (seen as city glow from far away)
        float bs = 0.06;
        float ba = lon * SR * cos(lat) / bs; float bb = lat * SR / bs;
        uint bh = hash3i(int(floor(ba)), int(floor(bb)), 4);
        float on = u01(bh) < 0.10 + 0.2 * hv ? 1.0 : 0.0;
        float bd = length(vec2(fract(ba) - 0.5, fract(bb) - 0.5)) * bs;
        float beacon = on * (1.0 - smoothstep(0.0012, 0.002, bd));
        float avgB = (0.10 + 0.2 * hv) * 3.14 * 0.0015 * 0.0015 / (bs * bs) * 6.0;
        beacon = mix(beacon, avgB, smoothstep(0.002, 0.01, fp));
        float blink = (u01(hashu(bh)) > 0.7) ? step(0.5, fract(time * 0.7 + u01(bh) * 7.0)) : 1.0;
        if (hull && abs(aux - 2.0) < 0.5) beacon = 0.0;
        col += vec3(1.0, 0.55, 0.3) * beacon * blink * (1.0 - vert) * 2.5;
    }
    if (hull && aux > 2.5 && aux < 7.5) {
        if (aux < 3.5) {
            // hangar interior: warm flood light, rows of ceiling lamps
            float lamp = 1.0 - smoothstep(0.25, 0.45, abs(fract(lon * SR * cos(lat) / 0.02) - 0.5) * 2.0);
            lamp = mix(lamp, 0.35, smoothstep(0.003, 0.012, fp));
            col += vec3(1.0, 0.82, 0.58) * (0.18 + 0.12 * hv) + vec3(1.0, 0.9, 0.75) * lamp * max(-dot(n, rad), 0.0) * 1.2;
        } else if (aux < 4.5) {
            col += vec3(1.0, 0.35, 0.1) * 0.03 * (0.5 + hv);        // warm fins
        } else if (aux < 5.5) {
            col += vec3(1.0, 0.45, 0.15) * 1.8;                      // chimney mouth
        } else if (aux < 6.5) {
            float blink = step(0.55, fract(time * 0.8 + hv * 5.0));
            col += vec3(1.0, 0.12, 0.08) * 5.0 * blink * (1.0 - smoothstep(0.002, 0.008, fp));   // mast tip
        }
    }
    if (mat > 3.5 && mat < 4.5) {
        // ships: engine glow + nav lights
        col += vec3(0.55, 0.75, 1.0) * hv * 8.0 + vec3(1.0, 0.85, 0.7) * 0.08;
    }
    if (mat > 5.5) {
        // polar bore: concentric emitter rings, energised during charge
        float charge = smoothstep(U.ev.x, U.ev.y, time) * U.ev3.w;
        float ring = smoothstep(0.35, 0.5, abs(fract(info.hv * 7.0) - 0.5)) * 0.0;
        float rings = 1.0 - smoothstep(0.03, 0.08, abs(fract(length(vec2(p.x, p.z)) / 1.5) - 0.5));
        col += vec3(0.6, 0.55, 1.0) * (rings * (0.05 + charge * 3.0)) + ring;
    }
    if (mat > 2.5 && mat < 3.5) {
        // crown spires light up along their length during charge
        float charge = smoothstep(U.ev.x, U.ev.y, time) * U.ev3.w;
        float h = (p.y - 77.0) / 16.0;
        float ribs = 1.0 - smoothstep(0.02, 0.06, abs(fract(h * 12.0 - time * 2.0 * charge) - 0.5));
        col += vec3(0.6, 0.5, 1.0) * ribs * charge * charge * 2.0 * smoothstep(0.0, 1.0, h);
    }
    return col;
}

vec3 shadeHero(vec3 p, vec3 rd, float t, float fp, SInfo info, vec3 n) {
    int i = int(info.aux + 0.5);
    float L = U.shipPos[i].w;
    float cls = U.shipDir[i].w;
    float thr = U.shipUp[i].w;
    float time = U.res.z;
    vec3 c; vec3 f; vec3 up; vec3 rt;
    heroFrame(i, c, f, up, rt);
    vec3 dq = p - c;
    vec3 q = vec3(dot(dq, f), dot(dq, up), dot(dq, rt)) / L;
    vec3 nl = vec3(dot(n, f), dot(n, up), dot(n, rt));
    float code = floor(info.hv + 1e-3);
    float hp = fract(info.hv);
    float fpL = fp / L;
    float xe; float plen; int nN; float ringR; float rn; vec3 pcol;
    heroDrive(cls, xe, plen, nN, ringR, rn, pcol);

    // ---- albedo: livery per class
    vec3 alb = cls < 2.5 ? vec3(0.34, 0.335, 0.32) : (cls < 3.5 ? vec3(0.19, 0.21, 0.24) : vec3(0.27, 0.25, 0.21));
    float rough = 0.5;
    if (cls < 2.5) {
        // ochre nose and ring lip, dark spine
        if (q.x > 0.36 || (abs(q.x + 0.34) < 0.012 && code < 0.5)) alb = vec3(0.40, 0.26, 0.08);
        if (q.y > 0.045 && q.x < 0.1 && code < 0.5) alb = vec3(0.16, 0.16, 0.17);
    } else if (cls < 3.5) {
        // pale bow with diagonal hazard stripes on its front edge, dark band
        if (q.x > 0.28) {
            alb = vec3(0.30, 0.31, 0.31);
            float st = step(0.5, fract((q.z + q.y) * 18.0));
            if (q.x > 0.488) alb = mix(alb, vec3(0.40, 0.30, 0.07), st);
        }
        if (abs(q.x + 0.05) < 0.02 && code < 0.5) alb = vec3(0.12, 0.13, 0.15);
    } else {
        // worn hauler, grime towards the drive
        alb *= 0.85 + 0.3 * vnoise(q * 60.0);
        alb *= 1.0 - 0.35 * smoothstep(-0.25, -0.5, q.x);
    }
    if (code > 0.5 && code < 1.5) { alb = vec3(0.10, 0.10, 0.11); rough = 0.7; }
    if (code > 1.5 && code < 2.5) { alb = vec3(0.02, 0.025, 0.03); rough = 0.05; }
    if (code > 3.5 && code < 4.5) alb = vec3(0.07, 0.07, 0.075);
    if (code > 4.5) {
        float hc = hp / 0.9;
        alb = hc < 0.3 ? vec3(0.27, 0.12, 0.07) : (hc < 0.55 ? vec3(0.34, 0.25, 0.10) : (hc < 0.8 ? vec3(0.16, 0.20, 0.24) : vec3(0.34, 0.33, 0.29)));
        alb *= 0.8 + 0.4 * vnoise(q * 90.0);
    }
    // panel lines and plate tones in ship coordinates, filtered by the footprint
    {
        vec2 uv = abs(nl.x) > abs(nl.y) && abs(nl.x) > abs(nl.z) ? vec2(q.y, q.z) : (abs(nl.y) > abs(nl.z) ? vec2(q.x, q.z) : vec2(q.x, q.y));
        float P = cls < 2.5 ? 0.04 : (cls < 3.5 ? 0.018 : 0.006);
        float lineAcc = 0.0;
        for (int k = 0; k < 2; k++) {
            float wdt = P * 0.05;
            float cover = 0.1;
            float m = min(abs(fract(uv.x / P) - 0.5), abs(fract(uv.y / (P * 1.7)) - 0.5));
            float line = 1.0 - smoothstep(0.5 - cover, 0.5 - cover * 0.3, m);
            float filt = smoothstep(wdt * 0.5, wdt * 3.0, fpL);
            lineAcc = max(lineAcc, mix(line, cover * 2.0, filt));
            P *= 0.4;
        }
        float P2 = cls < 2.5 ? 0.08 : (cls < 3.5 ? 0.036 : 0.012);
        float tone = u01(hash3i(int(floor(uv.x / P2)), int(floor(uv.y / (P2 * 1.7))), int(cls) * 31 + i));
        tone = mix(tone, 0.5, smoothstep(P2 * 0.2, P2, fpL));
        if (code < 1.5 || code > 4.5) alb *= (0.86 + 0.28 * tone) * (1.0 - 0.3 * lineAcc);
    }

    // ---- lighting
    vec3 L0 = xyz(U.sunDir);
    float ndl = dot(n, L0);
    float sh = 0.0;
    if (ndl > 0.0) sh = softShadow(p + n * fp * 2.0, L0, fp * 2.0, 40.0, fp);
    float ao = 1.0;
    {
        SInfo dummy; float aoS = 0.0;
        for (int k = 1; k <= 3; k++) {
            float hh = max(fp * 2.0, L * 0.008) * pow(3.0, float(k - 1));
            float dd = sdScene(p + n * hh, fp, false, dummy);
            aoS += max(hh - dd, 0.0) / hh * (1.0 / float(k));
        }
        ao = clamp(1.0 - aoS * 0.6, 0.2, 1.0);
    }
    vec3 hv = normalize(L0 - rd);
    float sp = pow(max(dot(n, hv), 0.0), mix(200.0, 30.0, rough)) * mix(1.2, 0.15, rough);
    float fres = 0.04 + 0.96 * pow(1.0 - max(dot(n, -rd), 0.0), 5.0);
    vec3 col = sunCol() * (alb * max(ndl, 0.0) + vec3(sp)) * sh;
    // planet shine, station bounce from below, space fill
    vec3 rad = normalize(p);
    vec3 pDir = normalize(vec3(0.0, PLY, 0.0) - p);
    float te = time - U.ev.w;
    vec3 pshine = vec3(0.04, 0.06, 0.10) * U.ev3.x + (te > 0.0 ? vec3(1.0, 0.5, 0.2) * (U.ev2.w * 0.06 + exp(-te * 1.5) * 0.6) : vec3(0.0));
    col += alb * pshine * max(dot(n, pDir) * 0.6 + 0.4, 0.0) * ao;
    float hullUp = max(dot(L0, rad), 0.0);
    col += alb * vec3(0.05, 0.05, 0.048) * hullUp * max(-dot(n, rad) * 0.7 + 0.3, 0.0) * ao * smoothstep(12.0, 2.0, length(p) - SR);
    col += alb * vec3(0.012, 0.014, 0.02) * ao;
    // inside the trench: its light transport, like the walls
    float r0 = length(p);
    float lat = asin(clamp(p.y / r0, -1.0, 1.0)); float lon = atan(p.z, p.x);
    float tz = lat * SR; float y = r0 - SR;
    if (abs(tz) < TR_HW && y < 0.0 && y > -TR_D) {
        vec3 eU = vec3(-sin(lon), 0.0, cos(lon));
        vec3 eZ = vec3(-sin(lat) * cos(lon), cos(lat), -sin(lat) * sin(lon));
        vec2 sCS = vec2(dot(L0, eZ), dot(L0, rad));
        vec4 sb = trenchSunBands(sCS);
        vec2 oCS = vec2(clamp(tz, -TR_HW + 0.002, TR_HW - 0.002), min(y, -0.002));
        float skyVF; vec3 domDir;
        vec3 trE = trenchIrradiance(n, eU, eZ, rad, oCS, lon * SR, time, sb, sCS, skyVF, domDir);
        col += alb * trE * ao;
        // glossy hull picks up the light strips: cheap reflection of the trench box
        vec3 rr = reflect(rd, n);
        vec2 d2 = vec2(dot(rr, eZ), dot(rr, rad));
        float tw = d2.x > 1e-5 ? (TR_HW - oCS.x) / d2.x : (d2.x < -1e-5 ? (-TR_HW - oCS.x) / d2.x : 1e9);
        float tf = d2.y < -1e-5 ? (-TR_D - oCS.y) / d2.y : 1e9;
        float to = d2.y > 1e-5 ? -oCS.y / d2.y : 1e9;
        float tt = min(tw, min(tf, to));
        vec3 Lr = vec3(0.004, 0.005, 0.008);
        float blur = (0.01 + 0.08 * rough) * tt + fp;
        if (tt == tw) Lr = trenchFaceRad(d2.x > 0.0 ? 1 : 0, oCS.y + tt * d2.y, blur, sb, sCS, time);
        else if (tt == tf) Lr = trenchFaceRad(2, oCS.x + tt * d2.x, blur, sb, sCS, time);
        col += Lr * fres * (1.0 - 0.6 * rough) * ao;
    }
    col += alb * heroEngineLight(p, n, i) * ao;

    // ---- emission
    if (code > 2.5 && code < 3.5) col += mix(pcol, vec3(1.0, 0.97, 0.92), 0.6) * (0.3 + 6.0 * thr);
    if (code > 1.5 && code < 2.5) col += vec3(0.6, 0.8, 1.0) * 0.03;
    if (code > 3.5 && code < 4.5) {
        // radiator panels: faint heat in bands, stronger near the root
        float band = 0.5 + 0.5 * sin(q.x * 220.0);
        col += vec3(0.7, 0.16, 0.05) * 0.035 * band * thr;
    }
    // lit windows: frigate bridge band, tender command block rows
    float vert = 1.0 - abs(nl.y);
    if (cls > 2.5 && cls < 3.5 && abs(q.x + 0.10) < 0.051 && abs(q.y - 0.11) < 0.007 && code < 0.5)
        col += vec3(1.0, 0.88, 0.7) * 0.9 * vert;
    if (cls > 3.5 && q.x > 0.33 && code < 0.5) {
        vec3 tu = normalize(cross(up, n) + f * 1e-4);
        float wm = windowMask(dot(dq, tu), dot(dq, up), fp, 0.45, uint(i * 7 + 3));
        col += vec3(1.0, 0.86, 0.62) * wm * smoothstep(0.4, 0.8, vert) * 0.9;
    }
    return col;
}

// plumes (emissive volume, analytic per nozzle, a few samples along the
// ray), nozzle glare and navigation lights of all hero ships
vec3 navGlow(vec3 ro, vec3 rd, float tmax, vec3 c, float rad, float inten, vec3 colr) {
    float t = dot(c - ro, rd);
    if (t < 0.0) return vec3(0.0);
    float occ = t > tmax + rad ? exp(-(t - tmax) / rad) : 1.0;
    float dist = length(ro + rd * t - c);
    float fp = max(t * U.res.w, 1e-6);
    float re = max(rad, fp * 0.7);
    // keep small lights visible as a dim point, like real nav lights
    float k = max(rad / re, 0.3);
    return colr * inten * occ * k * (exp(-(dist * dist) / (re * re)) * 2.0 + exp(-dist / (re * 3.0)) * 0.08);
}

vec3 heroFX(vec3 ro, vec3 rd, float tmax) {
    vec3 acc = vec3(0.0);
    int ns = int(U.misc.x);
    float time = U.res.z;
    for (int i = 0; i < 16; i++) {
        if (i >= ns) break;
        float L = U.shipPos[i].w;
        float cls = U.shipDir[i].w;
        float thr = U.shipUp[i].w;
        vec3 c; vec3 f; vec3 up; vec3 rt;
        heroFrame(i, c, f, up, rt);
        float xe; float plen; int nN; float ringR; float rn; vec3 pcol;
        heroDrive(cls, xe, plen, nN, ringR, rn, pcol);
        // ---- plume
        if (thr > 0.01) {
            vec3 a = c + f * (xe * L);
            vec3 ax = -f;
            float Lp = plen * L * (0.4 + 0.6 * thr);
            float rb = (ringR + rn * 3.2) * L;
            float tr;
            float dseg = segRayDist(ro, rd, a, a + ax * Lp, tmax, tr);
            float fpc = max(tr * U.res.w, 1e-6);
            float R = rb + fpc * 1.5;
            if (dseg < R) {
                vec3 w0 = ro - a;
                float s0 = dot(w0, ax); float sdv = dot(rd, ax);
                vec3 dperp = rd - ax * sdv; vec3 wperp = w0 - ax * s0;
                float A = dot(dperp, dperp); float B = dot(dperp, wperp); float C = dot(wperp, wperp) - R * R;
                float t0 = 0.0; float t1 = tmax;
                bool ok = true;
                if (A > 1e-9) {
                    float disc = B * B - A * C;
                    if (disc < 0.0) ok = false;
                    else { float sq = sqrt(disc); t0 = (-B - sq) / A; t1 = (-B + sq) / A; }
                } else if (C > 0.0) ok = false;
                if (abs(sdv) > 1e-7) {
                    float ta = -s0 / sdv; float tb = (Lp - s0) / sdv;
                    t0 = max(t0, min(ta, tb)); t1 = min(t1, max(ta, tb));
                } else if (s0 < 0.0 || s0 > Lp) ok = false;
                t0 = max(t0, 0.0); t1 = min(t1, tmax);
                if (ok && t1 > t0) {
                    int NS = 14;
                    float dt = (t1 - t0) / float(NS);
                    vec3 em = vec3(0.0);
                    for (int k = 0; k < 14; k++) {
                        float tk = t0 + (float(k) + 0.5) * dt;
                        vec3 x = ro + rd * tk;
                        vec3 v = x - a;
                        float s = dot(v, ax);
                        float sn = clamp(s / Lp, 0.0, 1.0);
                        float vy = dot(v, up) / L; float vz = dot(v, rt) / L;
                        float w = rn * (0.7 + 1.0 * sn);
                        float fpk = max(tk * U.res.w, 1e-6) / L;
                        float we = max(w, fpk * 0.7);
                        float dens = 0.0;
                        for (int m = 0; m < 4; m++) {
                            if (m >= nN) break;
                            vec2 o = heroNozzle(cls, m, ringR);
                            float r2 = (vy - o.x) * (vy - o.x) + (vz - o.y) * (vz - o.y);
                            dens += exp(-r2 / (we * we));
                        }
                        dens *= (w * w) / (we * we);
                        float diam = 1.0 + 0.45 * cos(s / (rn * L * 2.4) * TAU) * exp(-sn * 5.0);
                        float along = exp(-3.2 * sn) * smoothstep(0.0, 0.03, sn) * (1.0 - smoothstep(0.7, 1.0, sn)) * diam;
                        vec3 ec = mix(pcol, vec3(1.0, 0.97, 0.92), exp(-sn * 6.0));
                        em += ec * (dens * along / (w * L));
                    }
                    acc += em * dt * (0.55 * thr);
                }
            }
            // nozzle glare
            acc += navGlow(ro, rd, tmax, a - f * (0.02 * L), rn * L * 1.6, 0.6 * thr, mix(pcol, vec3(1.0), 0.5));
        }
        // ---- navigation lights: port red, starboard green, white strobe
        vec3 pR; vec3 pG; vec3 pW;
        if (cls < 1.5) continue;
        if (cls < 2.5) { pR = vec3(0.22, -0.01, -0.155); pG = vec3(0.22, -0.01, 0.155); pW = vec3(-0.40, 0.232, 0.0); }
        else if (cls < 3.5) { pR = vec3(0.45, 0.0, -0.236); pG = vec3(0.45, 0.0, 0.236); pW = vec3(-0.10, 0.135, 0.0); }
        else { pR = vec3(-0.14, 0.0, -0.345); pG = vec3(-0.14, 0.0, 0.345); pW = vec3(0.43, 0.081, 0.035); }
        float lr = 0.004 * L;
        acc += navGlow(ro, rd, tmax, c + (f * pR.x + up * pR.y + rt * pR.z) * L, lr, 1.4, vec3(1.0, 0.12, 0.08));
        acc += navGlow(ro, rd, tmax, c + (f * pG.x + up * pG.y + rt * pG.z) * L, lr, 1.4, vec3(0.1, 1.0, 0.35));
        float ph = fract(time * 0.75 + float(i) * 0.37);
        float strobe = (ph < 0.04 || abs(ph - 0.13) < 0.025) ? 1.0 : 0.0;
        acc += navGlow(ro, rd, tmax, c + (f * pW.x + up * pW.y + rt * pW.z) * L, lr, 5.0 * strobe, vec3(1.0, 1.0, 1.0));
    }
    return acc;
}

// ------------------------------------------------------------------ main pixel
// interleaved gradient noise: per-pixel value with blue-noise-like spectrum
float ign(float x, float y) { return fract(52.9829189 * fract(0.06711056 * x + 0.00583715 * y)); }

vec4 renderPixel(float px, float py) {
    float W = U.res.x; float Hh = U.res.y;
    float tanH = U.camPos.w;
    // sub-pixel position: the frame's R2 sample offset, rotated per pixel
    // (Cranley-Patterson) by two decorrelated gradient-noise values, so every
    // pixel gets a stratified sample set and the error is spread as blue noise
    float jx = 0.5; float jy = 0.5;
    if (U.jit.w > 1.5) {
        jx = fract(U.jit.x + ign(px, py));
        jy = fract(U.jit.y + ign(py + 41.0, px + 17.0));
    }
    float sx = (2.0 * (px + jx) / W - 1.0) * tanH * (W / Hh);
    float sy = (1.0 - 2.0 * (py + jy) / Hh) * tanH;
    vec3 ro = xyz(U.camPos);
    vec3 rd = normalize(xyz(U.camFwd) + xyz(U.camRight) * sx + xyz(U.camUp) * sy);
    float pixA = U.res.w;

    // station + ships
    float tStation = 1e12;
    vec3 col = vec3(0.0);
    SInfo info;
    info.mat = 0.0; info.hv = 0.0; info.scale = 1.0; info.aux = 0.0;
    vec2 bs = raySphere(ro, rd, vec3(0.0), BOUND_R);
    bool anyShips = false;
    float tShip0 = 1e12; float tShip1 = 0.0;
    int nsh = int(U.misc.x);
    for (int i = 0; i < 16; i++) {
        if (i >= nsh) break;
        vec2 hsph = raySphere(ro, rd, xyz(U.shipPos[i]), U.shipPos[i].w * 0.75 + pixA * length(xyz(U.shipPos[i]) - ro));
        if (hsph.y > 0.0) { anyShips = true; tShip0 = min(tShip0, max(hsph.x, 0.0)); tShip1 = max(tShip1, hsph.y); }
    }
    gShipRay = anyShips ? 1.0 : 0.0;
    if (bs.y > 0.0 || anyShips) {
        float t = bs.y > 0.0 ? max(bs.x, 0.0) : 1e12;
        float tEnd = bs.y > 0.0 ? bs.y : 0.0;
        if (anyShips) { t = min(t, tShip0); tEnd = max(tEnd, tShip1); }
        int maxS = int(U.misc.z);
        bool hit = false;
        bool left = false;
        float dLast = 1e9;
        float tPrev = t;
        for (int i = 0; i < 400; i++) {
            if (i >= maxS) break;
            vec3 p = ro + rd * t;
            float fp = max(t * pixA, 1e-5);
            float d = sdScene(p, fp, false, info);
            dLast = d;
            if (d < fp * 0.45) {
                // Landed deep inside: the step crossed a jump in the distance
                // bound (greebles stacked on a plateau next to the sample point
                // are invisible from beside it). Bisect back to the surface
                // instead of shading a point inside the solid.
                if (d < -fp && i > 0) {
                    float a = tPrev; float b = t;
                    for (int j = 0; j < 12; j++) {
                        float m = 0.5 * (a + b);
                        float fm = max(m * pixA, 1e-5);
                        if (sdScene(ro + rd * m, fm, false, info) < fm * 0.45) b = m; else a = m;
                    }
                    t = b;
                }
                hit = true; break;
            }
            tPrev = t;
            t += d * 0.9;
            if (t > tEnd) { left = true; break; }
        }
        // out of steps while crawling along the surface (grazing rays near the
        // horizon, the far end of the trench): shade where the ray got to
        // instead of letting the stars show through the station
        if (!hit && !left && dLast < max(t * pixA, 1e-5) * 6.0) hit = true;
        if (hit) {
            tStation = t;
            vec3 p = ro + rd * t;
            float fp = max(t * pixA, 1e-5);
            float d0 = sdScene(p, fp, true, info);
            float e = fp * 0.5;
            SInfo dm;
            vec3 n = normalize(vec3(
                sdScene(p + vec3(e, 0.0, 0.0), fp, false, dm) - sdScene(p - vec3(e, 0.0, 0.0), fp, false, dm),
                sdScene(p + vec3(0.0, e, 0.0), fp, false, dm) - sdScene(p - vec3(0.0, e, 0.0), fp, false, dm),
                sdScene(p + vec3(0.0, 0.0, e), fp, false, dm) - sdScene(p - vec3(0.0, 0.0, e), fp, false, dm)));
            if (dot(n, rd) > 0.0 && d0 > -fp) n = normalize(n - rd * dot(n, rd) * 1.01);
            col = info.mat > 7.5 ? shadeHero(p, rd, t, fp, info, n) : shadeStation(p, rd, t, fp, info, n);
        }
    }

    float depth = tStation;
    if (tStation > 1e11) {
        vec4 pl = renderPlanet(ro, rd, 1e12);
        if (pl.w > 0.0) { col = xyz(pl); depth = pl.w; }
        else {
            col = background(rd) + xyz(pl);
            depth = 1e12;
        }
    }
    if (tStation > 1e11) {
        float jit = u01(hash3i(int(px), int(py), int(U.res.z * 24.0 + 0.5) * 8 + int(U.jit.z)));
        vec4 vol = explosionVolume(ro, rd, depth, jit);
        col = col * vol.w + xyz(vol);
    }
    if (nsh > 0) col += heroFX(ro, rd, depth);
    col += weaponFX(ro, rd, depth);
    col += explosionFX(ro, rd, depth);
    return vec4(col, depth);
}
