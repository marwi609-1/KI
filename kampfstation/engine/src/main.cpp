// ostrakon renderer (ksr): CPU/iGPU SDF raymarcher for the Kampfstation previz.
#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <memory>
#include <random>
#include <string>
#include <thread>
#include <vector>

#include "kernel_cpu.h"
#include "shot.h"
#include "vkcompute.h"

#ifndef KSR_SPV_PATH
#define KSR_SPV_PATH "render.spv"
#endif

namespace fs = std::filesystem;
using Clock = std::chrono::steady_clock;

struct Options {
    std::string mode = "help";
    std::string shot = "scene/shot.txt";
    std::string out = "out";
    std::string backend = "cpu";
    std::string spv = KSR_SPV_PATH;
    int w = 960, h = 540;
    int threads = 10;
    int start = 0, end = -1;
    int steps = 300;
    int strip = 48;
    int step = 1;
    int mblur = 1;
    int spp = 1;        // minimum samples per pixel (each with its own shutter time and sub-pixel offset)
    bool taa = false;   // temporal filter (render mode, consecutive frames)
    double t = 0.0;
    std::vector<double> times;
    bool overwrite = false;
};

// ------------------------------------------------------------------ frame parameters
struct Fragments {
    struct F { D3 dir; double speed; D3 axis; double spin; D3 tang; double core, theta; int nb[12]; };
    std::vector<F> f;
    Fragments() {
        std::mt19937 rng(1234);
        std::uniform_real_distribution<double> U(0, 1);
        int n = 64;
        for (int i = 0; i < n; i++) {
            double y = 1 - 2 * (i + 0.5) / n;
            double r = std::sqrt(1 - y * y);
            double a = i * 2.39996323 + U(rng) * 0.6;
            D3 d = norm(D3(r * std::cos(a), y, r * std::sin(a)) + D3(U(rng) - 0.5, U(rng) - 0.5, U(rng) - 0.5) * 0.35);
            F fr;
            fr.dir = d;
            double toward = std::max(0.0, -d.y);  // side facing the station gets hit hardest
            fr.speed = 0.018 + 0.03 * U(rng) + 0.018 * toward * toward;
            fr.axis = norm(D3(U(rng) - 0.5, U(rng) - 0.5, U(rng) - 0.5));
            fr.spin = (U(rng) - 0.5) * 0.05;
            // lateral drift breaks the radial symmetry seen along the beam axis
            D3 rnd = norm(D3(U(rng) - 0.5, U(rng) - 0.5, U(rng) - 0.5));
            D3 tg = norm(rnd - d * dot(rnd, d));
            fr.tang = tg * (fr.speed * (0.15 + 0.5 * U(rng)));
            fr.core = 0.35 + 0.25 * U(rng);
            f.push_back(fr);
        }
        // 12 nearest neighbours (Voronoi cells on the sphere have ~6)
        for (int i = 0; i < n; i++) {
            std::vector<std::pair<double, int>> v;
            for (int j = 0; j < n; j++) if (j != i) v.push_back({-dot(f[i].dir, f[j].dir), j});
            std::sort(v.begin(), v.end());
            for (int k = 0; k < 12; k++) f[i].nb[k] = v[k].second;
        }
        // angular radius of each cell, by sampling
        for (auto& fr : f) fr.theta = 0.0;
        for (int s = 0; s < 60000; s++) {
            double z = 2 * U(rng) - 1, ph = 2 * M_PI * U(rng), rr = std::sqrt(1 - z * z);
            D3 u(rr * std::cos(ph), z, rr * std::sin(ph));
            int best = 0; double bd = -2;
            for (int i = 0; i < n; i++) { double dd = dot(u, f[i].dir); if (dd > bd) { bd = dd; best = i; } }
            f[best].theta = std::max(f[best].theta, std::acos(std::clamp(bd, -1.0, 1.0)));
        }
        for (auto& fr : f) fr.theta = std::min(fr.theta * 1.06 + 0.01, 1.4);
    }
};
static Fragments g_frag;

struct Timeline {
    double charge, converge, fire, impact, breakup;
};

Timeline timeline(const Shot& s) {
    Timeline tl;
    tl.charge = s.event("charge", 1e9);
    tl.converge = s.event("converge", 1e9);
    tl.fire = s.event("fire", 1e9);
    tl.impact = s.event("impact", 1e9);
    tl.breakup = s.event("breakup", tl.impact + 1.6);
    return tl;
}

void fillParams(const Shot& shot, double t, int w, int h, int steps, sh::Params& P, CamState* camOut = nullptr) {
    using sh::vec4;
    std::memset(&P, 0, sizeof(P));
    CamState c = shot.camera(t);
    if (camOut) *camOut = c;
    double tanH = std::tan(c.fov * 0.5 * M_PI / 180.0);
    double pixA = 2.0 * tanH / h;
    P.res = vec4(float(w), float(h), float(t), float(pixA));
    P.camPos = vec4(float(c.pos.x), float(c.pos.y), float(c.pos.z), float(tanH));
    P.camFwd = vec4(float(c.fwd.x), float(c.fwd.y), float(c.fwd.z), 0.0f);
    P.camRight = vec4(float(c.right.x), float(c.right.y), float(c.right.z), 1.0f);
    P.camUp = vec4(float(c.up.x), float(c.up.y), float(c.up.z), 0.0f);
    P.sunDir = vec4(float(shot.sun.x), float(shot.sun.y), float(shot.sun.z), float(shot.sunI));
    Timeline tl = timeline(shot);
    P.ev = vec4(float(tl.charge), float(tl.converge), float(tl.fire), float(tl.impact));
    double te = t - tl.impact, tb = t - tl.breakup;
    double fireR = tb > 0 ? 0.55 + 0.9 * (1 - std::exp(-tb / 6.0)) : 0.0;
    double fireI = tb > 0 ? 2.4 * (1 - std::exp(-tb * 2.0)) * std::exp(-tb / 10.0) : 0.0;
    double shockR = tb > 0 ? 1.02 + 0.35 * tb : 0.0;
    P.ev2 = vec4(float(tl.breakup), float(fireR), float(shockR), float(fireI));
    double atm = tb > 0 ? std::exp(-tb / 2.5) : 1.0;
    double crack = te > 0 ? std::min(1.0, te / (tl.breakup - tl.impact)) : 0.0;
    double heat = te > 0 ? std::min(1.0, te / 1.0) * (tb > 0 ? 0.25 + 0.75 * std::exp(-tb / 22.0) : 1.0) : 0.0;
    double fade = 1.0;
    if (te > 1.2) fade = std::max(0.0, 1.0 - (te - 1.2) / 2.5);
    P.ev3 = vec4(float(atm), float(crack), float(heat), float(fade));
    // fragments
    int nf = int(g_frag.f.size());
    for (int i = 0; i < nf && i < 64; i++) {
        const auto& f = g_frag.f[i];
        double disp = tb > 0 ? f.speed * tb / (1.0 + 0.015 * tb) : 0.0;
        double drift = tb > 0 ? tb / (1.0 + 0.015 * tb) : 0.0;
        D3 off = f.tang * drift;
        P.frag[i] = vec4(float(f.dir.x), float(f.dir.y), float(f.dir.z), float(disp));
        P.fragRot[i] = vec4(float(f.axis.x), float(f.axis.y), float(f.axis.z), float(tb > 0 ? f.spin * tb : 0.0));
        P.fragOff[i] = vec4(float(off.x), float(off.y), float(off.z), float(f.core));
        // bounding sphere around the tumble centre cc = dir * FRAG_CC (rotations keep distances to cc)
        const double cc = 0.62;
        auto cd = [&](double r, double th) { double px = r * std::cos(th) - cc, py = r * std::sin(th); return std::sqrt(px * px + py * py); };
        double rr = std::max({cd(1.0, 0.0), cd(1.0, f.theta), cd(f.core, 0.0), cd(f.core, f.theta)}) + 0.05;
        rr += disp * 0.45;  // per-piece extra motion in the kernel stays below 0.37 * disp
        D3 c = f.dir * (cc + disp) + off;
        P.fragB[i] = vec4(float(c.x), float(c.y), float(c.z), float(rr));
        float pk[4];
        for (int k = 0; k < 4; k++) pk[k] = float(f.nb[3 * k] | (f.nb[3 * k + 1] << 6) | (f.nb[3 * k + 2] << 12));
        P.fragNb[i] = vec4(pk[0], pk[1], pk[2], pk[3]);
    }
    // hero ships near enough to matter (ship + plume, at least ~0.3 px);
    // more than 16 candidates: keep the ones that appear largest
    std::vector<std::pair<double, ShipState>> cand;
    for (size_t i = 0; i < shot.shipCount(); i++) {
        ShipState s = shot.shipState(i, t);
        double dist = len(s.pos - c.pos);
        double ext = s.L * 3.0;
        if (dist > ext / pixA * 0.3 + ext) continue;
        cand.push_back({ext / std::max(dist, 1e-3), s});
    }
    std::stable_sort(cand.begin(), cand.end(), [](const auto& a, const auto& b) { return a.first > b.first; });
    int ns = 0;
    for (const auto& cs : cand) {
        if (ns >= 16) break;
        const ShipState& s = cs.second;
        P.shipPos[ns] = vec4(float(s.pos.x), float(s.pos.y), float(s.pos.z), float(s.L));
        P.shipDir[ns] = vec4(float(s.fwd.x), float(s.fwd.y), float(s.fwd.z), float(s.cls));
        P.shipUp[ns] = vec4(float(s.up.x), float(s.up.y), float(s.up.z), float(s.thr));
        ns++;
    }
    P.misc = vec4(float(ns), float(nf), float(steps), 0.0f);
}

// ------------------------------------------------------------------ image buffers
struct Image {
    int w = 0, h = 0;
    std::vector<float> px;  // rgba, a = depth
    float* at(int x, int y) { return &px[(size_t(y) * w + x) * 4]; }
};

void renderCPU(const sh::Params& P, int w, int h, int threads, Image& img) {
    sh::U = P;
    img.w = w; img.h = h;
    img.px.assign(size_t(w) * h * 4, 0.0f);
    std::atomic<int> next{0};
    auto work = [&]() {
        for (;;) {
            int y = next.fetch_add(1);
            if (y >= h) break;
            for (int x = 0; x < w; x++) {
                sh::vec4 c = sh::renderPixel(float(x), float(y));
                float* o = img.at(x, y);
                o[0] = c.x; o[1] = c.y; o[2] = c.z; o[3] = c.w;
            }
        }
    };
    std::vector<std::thread> th;
    for (int i = 0; i < threads; i++) th.emplace_back(work);
    for (auto& t : th) t.join();
}

// ------------------------------------------------------------------ sprites
struct Sprite { D3 pos; D3 prev; double inten; float r, g, b; bool flat = false; };

static double hashd(uint32_t i, uint32_t k) { return sh::u01(sh::hash3i(int(i), int(k), 4242)); }

void gatherSprites(const Shot& shot, double t, std::vector<Sprite>& out) {
    const double dt = 1.0 / 48.0;  // half-frame shutter
    // ambient orbital traffic around the station
    for (uint32_t i = 0; i < 1100; i++) {
        double alt = std::exp(std::log(0.8) + (std::log(70.0) - std::log(0.8)) * hashd(i, 1));
        double r = 80.0 + alt;
        double tilt = hashd(i, 2) < 0.7 ? (hashd(i, 3) - 0.5) * 0.25 : (hashd(i, 3) - 0.5) * 2.6;
        double node = hashd(i, 4) * 2 * M_PI;
        double v = (0.3 + 1.6 * hashd(i, 5)) * (hashd(i, 6) < 0.5 ? 1 : -1);
        double ph = hashd(i, 7) * 2 * M_PI;
        auto posAt = [&](double tt) {
            double a = ph + v / r * tt;
            D3 p(r * std::cos(a), 0, r * std::sin(a));
            // tilt around x, then rotate node around y
            D3 q(p.x, p.z * std::sin(tilt), p.z * std::cos(tilt));
            return D3(q.x * std::cos(node) - q.z * std::sin(node), q.y, q.x * std::sin(node) + q.z * std::cos(node));
        };
        Sprite s;
        s.pos = posAt(t);
        s.prev = posAt(t - dt);
        double c = hashd(i, 8);
        if (c < 0.6) { s.r = 0.85f; s.g = 0.92f; s.b = 1.0f; }
        else if (c < 0.85) { s.r = 1.0f; s.g = 0.7f; s.b = 0.35f; }
        else { s.r = 1.0f; s.g = 0.25f; s.b = 0.15f; }
        double blink = hashd(i, 9) < 0.3 ? (std::fmod(t * 1.3 + hashd(i, 10) * 5, 1.0) < 0.15 ? 1.0 : 0.0) : 1.0;
        s.inten = (0.4 + 1.6 * hashd(i, 11) * hashd(i, 12)) * blink;
        if (s.inten > 0) out.push_back(s);
    }
    // planetary debris after breakup
    Timeline tl = timeline(shot);
    double tb = t - tl.breakup;
    if (tb > 0) {
        D3 PC(0, sh::PLY, 0);
        double PRd = sh::PR;
        for (uint32_t i = 0; i < 16000; i++) {
            D3 d = norm(D3(hashd(i, 20) - 0.5, hashd(i, 21) - 0.5, hashd(i, 22) - 0.5));
            if (hashd(i, 23) < 0.35) d = norm(d + D3(0, -1.2, 0));  // ejecta toward the station
            double r0 = PRd * (0.5 + 0.5 * hashd(i, 24));
            double sp = PRd * (0.03 + 0.12 * std::pow(hashd(i, 25), 2.0));
            auto posAt = [&](double tt) { double k = std::max(tt, 0.0); return PC + d * (r0 + sp * k / (1 + 0.01 * k)); };
            Sprite s;
            s.flat = true;
            s.pos = posAt(tb);
            s.prev = posAt(tb - dt);
            double cool = std::exp(-tb / (3.0 + 12.0 * hashd(i, 26)));
            if (hashd(i, 27) < 0.55) {  // cold rock, sunlit
                s.inten = 0.35 + 0.3 * hashd(i, 28);
                s.r = 0.75f; s.g = 0.68f; s.b = 0.6f;
            } else {
                s.inten = 2.0 * cool + 0.1;
                s.r = 1.0f; s.g = float(0.35 + 0.4 * cool); s.b = float(0.1 + 0.2 * cool);
            }
            out.push_back(s);
        }
    }
}

void drawSprites(const std::vector<Sprite>& sp, const CamState& c, double tanH, Image& img) {
    int w = img.w, h = img.h;
    double aspect = double(w) / h;
    auto project = [&](const D3& p, double& sx, double& sy, double& dist) {
        D3 v = p - c.pos;
        double z = dot(v, c.fwd);
        if (z <= 0.01) return false;
        dist = len(v);
        sx = (dot(v, c.right) / z / (tanH * aspect) * 0.5 + 0.5) * w - 0.5;
        sy = (0.5 - dot(v, c.up) / z / tanH * 0.5) * h - 0.5;
        return true;
    };
    double resScale = h / 540.0;
    for (const auto& s : sp) {
        double x1, y1, d1, x0, y0, d0;
        if (!project(s.pos, x1, y1, d1)) continue;
        if (!project(s.prev, x0, y0, d0)) { x0 = x1; y0 = y1; }
        if (x1 < -20 || y1 < -20 || x1 > w + 20 || y1 > h + 20) continue;
        double I = s.flat ? s.inten * 0.45 : s.inten * std::clamp(25.0 / d1, 0.03, 2.5);
        double segLen = std::hypot(x1 - x0, y1 - y0);
        if (segLen > 60 * resScale) { x0 = x1; y0 = y1; segLen = 0; }
        int n = std::max(1, int(segLen) + 1);
        double rad = 0.7 * resScale;
        for (int k = 0; k < n; k++) {
            double f = n == 1 ? 1.0 : double(k) / (n - 1);
            double sx = x0 + (x1 - x0) * f, sy = y0 + (y1 - y0) * f;
            double e = I / n;
            int ix0 = int(std::floor(sx - 2 * rad)), ix1 = int(std::ceil(sx + 2 * rad));
            int iy0 = int(std::floor(sy - 2 * rad)), iy1 = int(std::ceil(sy + 2 * rad));
            for (int yy = std::max(iy0, 0); yy <= std::min(iy1, h - 1); yy++)
                for (int xx = std::max(ix0, 0); xx <= std::min(ix1, w - 1); xx++) {
                    float* o = img.at(xx, yy);
                    if (o[3] < d1 * 0.999) continue;  // occluded
                    double dd = (xx - sx) * (xx - sx) + (yy - sy) * (yy - sy);
                    double g = std::exp(-dd / (rad * rad)) * e;
                    o[0] += float(g * s.r); o[1] += float(g * s.g); o[2] += float(g * s.b);
                }
        }
    }
}

// ------------------------------------------------------------------ post
static int g_postThreads = 4;
template <class F> void parallelRows(int n, F fn) {
    int T = std::max(1, std::min(g_postThreads, n));
    std::atomic<int> next{0};
    std::vector<std::thread> th;
    for (int i = 0; i < T; i++)
        th.emplace_back([&]() { for (int y; (y = next.fetch_add(1)) < n;) fn(y); });
    for (auto& t : th) t.join();
}
struct Plane { int w, h; std::vector<float> c; };

Plane down2(const Plane& a) {
    Plane b{std::max(1, a.w / 2), std::max(1, a.h / 2), {}};
    b.c.assign(size_t(b.w) * b.h * 3, 0);
    parallelRows(b.h, [&](int y) {
        for (int x = 0; x < b.w; x++)
            for (int k = 0; k < 3; k++) {
                float s = 0;
                for (int j = 0; j < 2; j++)
                    for (int i = 0; i < 2; i++) {
                        int xx = std::min(2 * x + i, a.w - 1), yy = std::min(2 * y + j, a.h - 1);
                        s += a.c[(size_t(yy) * a.w + xx) * 3 + k];
                    }
                b.c[(size_t(y) * b.w + x) * 3 + k] = s * 0.25f;
            }
    });
    return b;
}

void blur(Plane& a) {
    const float wts[5] = {0.0625f, 0.25f, 0.375f, 0.25f, 0.0625f};
    std::vector<float> tmp(a.c.size());
    for (int pass = 0; pass < 2; pass++) {
        parallelRows(a.h, [&](int y) {
            for (int x = 0; x < a.w; x++)
                for (int k = 0; k < 3; k++) {
                    float s = 0;
                    for (int i = -2; i <= 2; i++) {
                        int xx = std::clamp(x + i, 0, a.w - 1);
                        s += wts[i + 2] * a.c[(size_t(y) * a.w + xx) * 3 + k];
                    }
                    tmp[(size_t(y) * a.w + x) * 3 + k] = s;
                }
        });
        parallelRows(a.h, [&](int y) {
            for (int x = 0; x < a.w; x++)
                for (int k = 0; k < 3; k++) {
                    float s = 0;
                    for (int i = -2; i <= 2; i++) {
                        int yy = std::clamp(y + i, 0, a.h - 1);
                        s += wts[i + 2] * tmp[(size_t(yy) * a.w + x) * 3 + k];
                    }
                    a.c[(size_t(y) * a.w + x) * 3 + k] = s;
                }
        });
    }
}

void sampleBilinear(const Plane& p, double u, double v, float out[3]) {
    double x = u * p.w - 0.5, y = v * p.h - 0.5;
    int x0 = int(std::floor(x)), y0 = int(std::floor(y));
    double fx = x - x0, fy = y - y0;
    for (int k = 0; k < 3; k++) out[k] = 0;
    for (int j = 0; j < 2; j++)
        for (int i = 0; i < 2; i++) {
            int xx = std::clamp(x0 + i, 0, p.w - 1), yy = std::clamp(y0 + j, 0, p.h - 1);
            double wgt = (i ? fx : 1 - fx) * (j ? fy : 1 - fy);
            for (int k = 0; k < 3; k++) out[k] += float(wgt * p.c[(size_t(yy) * p.w + xx) * 3 + k]);
        }
}

static float aces(float x) { return std::clamp((x * (2.51f * x + 0.03f)) / (x * (2.43f * x + 0.59f) + 0.14f), 0.0f, 1.0f); }

// Lens flare in screen space: only light far above everything else in the
// film (the firing beams, the convergence point, the impact; HDR > ~10 while
// the hull stays below ~8) gets through the threshold, so the flare appears
// with the shot and needs no timeline. Ghosts are mirrored through the image
// centre at several scales with a slight per-channel spread (dispersion of the
// lens elements), a halo ring sits at a fixed radius, and a soft six-pointed
// starburst comes from the aperture blades.
Plane lensFlare(const Image& img) {
    const float T = 10.0f;
    Plane b{img.w, img.h, {}};
    b.c.resize(size_t(img.w) * img.h * 3);
    for (size_t i = 0; i < size_t(img.w) * img.h; i++)
        for (int k = 0; k < 3; k++) {
            float v = img.px[i * 4 + k];
            b.c[i * 3 + k] = std::isfinite(v) ? std::min(std::max(v - T, 0.0f), 400.0f) : 0.0f;
        }
    Plane q = down2(down2(b));
    blur(q);
    float total = 0;
    for (float v : q.c) total += v;
    Plane f{q.w, q.h, {}};
    f.c.assign(q.c.size(), 0.0f);
    if (total <= 0.0f) return f;
    // ghosts are defocused images of the source: sample a strongly blurred copy
    Plane qb = down2(q);
    for (int i = 0; i < 3; i++) blur(qb);
    const double asp = double(q.w) / q.h;
    // ghost scale (negative: mirrored), strength, tint
    const struct { double s, g; float r, gg, bb; } gh[] = {
        {-0.55, 0.010, 0.55f, 0.75f, 1.00f}, {-1.15, 0.006, 1.00f, 0.80f, 0.50f}, {-0.30, 0.014, 0.70f, 1.00f, 0.75f},
        {-1.65, 0.004, 0.60f, 0.70f, 1.00f}, {0.42, 0.005, 1.00f, 0.65f, 0.80f}, {-0.85, 0.008, 0.80f, 0.90f, 1.00f}};
    parallelRows(q.h, [&](int y) {
        for (int x = 0; x < q.w; x++) {
            double u = (x + 0.5) / q.w, v = (y + 0.5) / q.h;
            float o[3] = {0, 0, 0};
            double cx = u - 0.5, cy = v - 0.5;
            for (const auto& g : gh) {
                for (int k = 0; k < 3; k++) {
                    double sc = 1.0 / (g.s * (1.0 + 0.025 * (k - 1)));   // lateral colour
                    double su = 0.5 + cx * sc, sv = 0.5 + cy * sc;
                    if (su < 0 || su > 1 || sv < 0 || sv > 1) continue;
                    float smp[3];
                    sampleBilinear(qb, su, sv, smp);
                    // ghosts fade towards the edge of the lens
                    double rr = std::hypot((su - 0.5) * asp, sv - 0.5);
                    double fall = std::max(0.0, 1.0 - rr * 1.4);
                    float tint = k == 0 ? g.r : (k == 1 ? g.gg : g.bb);
                    o[k] += float(smp[k] * g.g * 4.0 * fall * tint * std::abs(sc));
                }
            }
            // halo: light from the mirrored point at a fixed radius
            double len = std::hypot(cx * asp, cy);
            if (len > 1e-4) {
                double hu = cx * asp / len, hv = cy / len;
                for (int k = 0; k < 3; k++) {
                    double R = 0.42 * (1.0 + 0.012 * (k - 1));
                    double su = 0.5 + (cx - hu * R / asp), sv = 0.5 + (cy - hv * R);
                    if (su < 0 || su > 1 || sv < 0 || sv > 1) continue;
                    float smp[3];
                    sampleBilinear(qb, su, sv, smp);
                    double ring = std::exp(-std::pow((len - R) / 0.06, 2.0)) * 0.5 + 0.5;
                    o[k] += float(smp[k] * 0.007 * ring);
                }
            }
            // starburst: six rays (three lines through the source)
            for (int r = 0; r < 3; r++) {
                double a = 0.26 + r * M_PI / 3.0;
                double dx = std::cos(a) / q.w * 1.5, dy = std::sin(a) / q.h * 1.5 * asp / asp;
                for (int i = 1; i <= 28; i++) {
                    float wgt = 0.010f * std::exp(-i * 0.11f);
                    float s1[3], s2[3];
                    sampleBilinear(q, u + dx * i, v + dy * i, s1);
                    sampleBilinear(q, u - dx * i, v - dy * i, s2);
                    for (int k = 0; k < 3; k++) o[k] += (s1[k] + s2[k]) * wgt;
                }
            }
            float* d = &f.c[(size_t(y) * q.w + x) * 3];
            d[0] = o[0]; d[1] = o[1]; d[2] = o[2];
        }
    });
    blur(f);
    return f;
}

std::vector<uint8_t> postProcess(Image& img, int frameIndex) {
    int w = img.w, h = img.h;
    Plane base{w, h, {}};
    base.c.resize(size_t(w) * h * 3);
    for (size_t i = 0; i < size_t(w) * h; i++)
        for (int k = 0; k < 3; k++) {
            float v = img.px[i * 4 + k];
            if (!std::isfinite(v)) v = 0;
            base.c[i * 3 + k] = std::max(v - 1.0f, 0.0f) + v * 0.01f;
        }
    std::vector<Plane> levels;
    Plane cur = down2(base);
    for (int l = 0; l < 6 && cur.w > 4 && cur.h > 4; l++) {
        Plane b = cur;
        blur(b);
        levels.push_back(b);
        cur = down2(cur);
    }
    const float lw[6] = {0.12f, 0.09f, 0.07f, 0.05f, 0.04f, 0.03f};
    Plane flare = lensFlare(img);
    std::vector<uint8_t> out(size_t(w) * h * 3);
    parallelRows(h, [&](int y) {
        for (int x = 0; x < w; x++) {
            float* p = img.at(x, y);
            float c[3] = {p[0], p[1], p[2]};
            for (int k = 0; k < 3; k++) if (!std::isfinite(c[k])) c[k] = 0;
            double u = (x + 0.5) / w, v = (y + 0.5) / h;
            for (size_t l = 0; l < levels.size(); l++) {
                float s[3];
                sampleBilinear(levels[l], u, v, s);
                for (int k = 0; k < 3; k++) c[k] += s[k] * lw[l] * 0.9f;
            }
            {
                float s[3];
                sampleBilinear(flare, u, v, s);
                for (int k = 0; k < 3; k++) c[k] += s[k];
            }
            double dx = u - 0.5, dy = (v - 0.5) * double(h) / w;
            float vig = float(1.0 - 0.55 * (dx * dx + dy * dy) * 2.2);
            uint32_t hh = sh::hash3i(x, y, frameIndex);
            float grain = (sh::u01(hh) - 0.5f) * 0.018f;
            for (int k = 0; k < 3; k++) {
                float e = c[k] * vig * 1.15f;
                float tm = aces(e);
                // light grade: cool shadows, warm highlights
                const float lift[3] = {0.004f, 0.007f, 0.012f};
                tm = tm + lift[k] * (1.0f - tm);
                float g = std::pow(std::max(tm, 0.0f), 1.0f / 2.2f) + grain;
                out[(size_t(y) * w + x) * 3 + k] = uint8_t(std::clamp(g * 255.0f + 0.5f, 0.0f, 255.0f));
            }
        }
    });
    return out;
}

// ------------------------------------------------------------------ temporal filter
// Reprojects the previous (already filtered) frame into the current one through
// depth and the two camera states, samples it with Catmull-Rom, clips it to the
// colour box of the current 3x3 neighbourhood (YCoCg of tone-compressed colour,
// so HDR highlights do not dominate) and blends. Moving ships, beams and debris
// reproject wrongly through the camera alone; the clip turns that into "no
// history" instead of a ghost.
struct TaaState { Image img; CamState cam; int frame = -1000000; };

static inline void tcompress(const float* c, float o[3]) {
    float l = std::max({c[0], c[1], c[2], 0.0f});
    float k = 1.0f / (1.0f + l);
    float r = c[0] * k, g = c[1] * k, b = c[2] * k;
    o[0] = 0.25f * r + 0.5f * g + 0.25f * b;   // Y
    o[1] = 0.5f * r - 0.5f * b;                // Co
    o[2] = -0.25f * r + 0.5f * g - 0.25f * b;  // Cg
}
static inline void texpand(const float* y, float c[3]) {
    float r = y[0] + y[1] - y[2], g = y[0] + y[2], b = y[0] - y[1] - y[2];
    float l = std::clamp(std::max({r, g, b, 0.0f}), 0.0f, 0.999f);
    float k = 1.0f / (1.0f - l);
    c[0] = std::max(r, 0.0f) * k; c[1] = std::max(g, 0.0f) * k; c[2] = std::max(b, 0.0f) * k;
}

void temporalFilter(Image& cur, const CamState& cc, const TaaState& hist, float alpha) {
    int w = cur.w, h = cur.h;
    const Image& prev = hist.img;
    const CamState& pc = hist.cam;
    double asp = double(w) / h;
    double tc = std::tan(cc.fov * 0.5 * M_PI / 180.0), tp = std::tan(pc.fov * 0.5 * M_PI / 180.0);
    // compressed copies of both frames
    std::vector<float> cy(size_t(w) * h * 3), py(size_t(w) * h * 3);
    parallelRows(h, [&](int y) {
        for (int x = 0; x < w; x++) {
            size_t i = size_t(y) * w + x;
            float a[4], b[4];
            for (int k = 0; k < 3; k++) { a[k] = cur.px[i * 4 + k]; b[k] = prev.px[i * 4 + k]; if (!std::isfinite(a[k])) a[k] = 0; if (!std::isfinite(b[k])) b[k] = 0; }
            tcompress(a, &cy[i * 3]);
            tcompress(b, &py[i * 3]);
        }
    });
    Image out = cur;
    parallelRows(h, [&](int y) {
        for (int x = 0; x < w; x++) {
            size_t i = size_t(y) * w + x;
            float d = cur.px[i * 4 + 3];
            double sx = (2.0 * (x + 0.5) / w - 1.0) * tc * asp, sy = (1.0 - 2.0 * (y + 0.5) / h) * tc;
            D3 rd = norm(cc.fwd + cc.right * sx + cc.up * sy);
            D3 r = d < 1e11f ? (cc.pos + rd * double(d)) - pc.pos : rd;
            double z = dot(r, pc.fwd);
            if (z <= 1e-6) continue;
            double u = dot(r, pc.right) / z / (tp * asp), v = dot(r, pc.up) / z / tp;
            double fx = (u + 1.0) * 0.5 * w - 0.5, fy = (1.0 - v) * 0.5 * h - 0.5;
            if (fx < 0.0 || fy < 0.0 || fx > w - 1.0 || fy > h - 1.0) continue;
            // Catmull-Rom 4x4 on the compressed history
            int ix = int(std::floor(fx)), iy = int(std::floor(fy));
            double tx = fx - ix, ty = fy - iy;
            auto cr = [](double t, double wv[4]) {
                double t2 = t * t, t3 = t2 * t;
                wv[0] = -0.5 * t3 + t2 - 0.5 * t; wv[1] = 1.5 * t3 - 2.5 * t2 + 1.0;
                wv[2] = -1.5 * t3 + 2.0 * t2 + 0.5 * t; wv[3] = 0.5 * t3 - 0.5 * t2;
            };
            double wx[4], wy[4]; cr(tx, wx); cr(ty, wy);
            float hc[3] = {0, 0, 0};
            for (int j = 0; j < 4; j++) {
                int yy = std::clamp(iy - 1 + j, 0, h - 1);
                for (int k = 0; k < 4; k++) {
                    int xx = std::clamp(ix - 1 + k, 0, w - 1);
                    float ww = float(wx[k] * wy[j]);
                    const float* q = &py[(size_t(yy) * w + xx) * 3];
                    hc[0] += q[0] * ww; hc[1] += q[1] * ww; hc[2] += q[2] * ww;
                }
            }
            // neighbourhood statistics of the current frame
            float m1[3] = {0, 0, 0}, m2[3] = {0, 0, 0};
            for (int j = -1; j <= 1; j++) for (int k = -1; k <= 1; k++) {
                const float* q = &cy[(size_t(std::clamp(y + j, 0, h - 1)) * w + std::clamp(x + k, 0, w - 1)) * 3];
                for (int c = 0; c < 3; c++) { m1[c] += q[c]; m2[c] += q[c] * q[c]; }
            }
            const float* cc3 = &cy[i * 3];
            float mu[3], ext[3];
            for (int c = 0; c < 3; c++) {
                mu[c] = m1[c] / 9.0f;
                float sd = std::sqrt(std::max(m2[c] / 9.0f - mu[c] * mu[c], 0.0f));
                ext[c] = 1.0f * sd + 0.004f;
            }
            // clip the history toward the box centre (variance clipping)
            float dv[3] = {hc[0] - mu[0], hc[1] - mu[1], hc[2] - mu[2]};
            float sc = 1.0f;
            for (int c = 0; c < 3; c++) if (std::fabs(dv[c]) > ext[c]) sc = std::min(sc, ext[c] / std::fabs(dv[c]));
            float hcl[3] = {mu[0] + dv[0] * sc, mu[1] + dv[1] * sc, mu[2] + dv[2] * sc};
            // fast image motion: the shutter already integrates it and the
            // resampled history only softens, so trust the current frame more
            float mv = float(std::hypot(fx - x, fy - y));
            float a = alpha + (1.0f - alpha) * std::clamp((mv - 1.5f) / 12.0f, 0.0f, 0.75f);
            float bl[3];
            for (int c = 0; c < 3; c++) bl[c] = hcl[c] + (cc3[c] - hcl[c]) * a;
            float rgb[3];
            texpand(bl, rgb);
            float* o = out.at(x, y);
            o[0] = rgb[0]; o[1] = rgb[1]; o[2] = rgb[2];
        }
    });
    cur = std::move(out);
}

void writePPM(const std::string& path, const std::vector<uint8_t>& rgb, int w, int h) {
    std::string tmp = path + ".tmp";
    FILE* f = std::fopen(tmp.c_str(), "wb");
    if (!f) throw std::runtime_error("cannot write " + path);
    std::fprintf(f, "P6\n%d %d\n255\n", w, h);
    std::fwrite(rgb.data(), 1, rgb.size(), f);
    std::fclose(f);
    fs::rename(tmp, path);  // atomic: a frame file exists only when complete
}

// ------------------------------------------------------------------ driver
// Camera clearance: lift the camera radially wherever the path would intersect
// hull geometry, then smooth the lift over +-0.5 s so it never jumps.
void computeClearance(Shot& shot, int steps) {
    int n = int(std::round(shot.duration * shot.fps)) + 1;
    std::vector<double> need(n, 0.0);
    shot.lift.assign(n, 0.0);
    const double margin = 0.035;  // km
    for (int f = 0; f < n; f++) {
        double t = f / shot.fps;
        sh::Params P;
        fillParams(shot, t, 64, 64, steps, P);
        P.misc.w = 1.0f;  // ignore traffic
        P.misc.x = 0.0f;  // and hero ships: they are choreographed around the camera
        sh::U = P;
        D3 pos = shot.camera(t).pos;
        if (len(pos) > 82.5 && !(pos.y > 55)) continue;
        D3 up = norm(pos);
        double lift = 0;
        for (int it = 0; it < 40; it++) {
            D3 q = pos + up * lift;
            sh::SInfo inf;
            double d = sh::sdScene(sh::vec3(float(q.x), float(q.y), float(q.z)), 1e-4f, false, inf);
            if (d >= margin) break;
            lift += std::max(margin - d, 0.005);
        }
        need[f] = lift;
    }
    int R = int(shot.fps * 0.5);
    std::vector<double> mx(n, 0.0);
    for (int f = 0; f < n; f++)
        for (int k = -R; k <= R; k++) mx[f] = std::max(mx[f], need[std::clamp(f + k, 0, n - 1)]);
    for (int f = 0; f < n; f++) {
        double s = 0, ws = 0;
        for (int k = -R; k <= R; k++) { double w = std::exp(-double(k * k) / (0.3 * R * R)); s += w * mx[std::clamp(f + k, 0, n - 1)]; ws += w; }
        shot.lift[f] = s / ws;
    }
    double mxl = 0; for (double l : shot.lift) mxl = std::max(mxl, l);
    std::fprintf(stderr, "[ksr] camera clearance: max lift %.0f m\n", mxl * 1000);
}

// ------------------------------------------------------------------ sound data
// Trench traffic as individual ships (mirrors trenchTraffic in the kernel):
// every ship within `range` km of p, with a stable id per lane and cell.
struct TrafficShip { int id; D3 pos; double L; double spd; };
static D3 trenchToWorld(double u, double tz, double y) {
    double r = sh::SR + y, lon = u / sh::SR, lat = tz / sh::SR;
    return D3(r * std::cos(lat) * std::cos(lon), r * std::sin(lat), r * std::cos(lat) * std::sin(lon));
}
void trafficShips(double t, const D3& p, double range, std::vector<TrafficShip>& out) {
    out.clear();
    double r = len(p), lat = std::asin(p.y / r), lon = std::atan2(p.z, p.x);
    double u = lon * sh::SR, y = r - sh::SR, tz = lat * sh::SR;
    if (std::fabs(tz) > sh::TR_HW + range || y > range) return;
    for (int j = 0; j < 7; j++) {
        uint32_t h = sh::hash3i(j, 77, 5);
        double laneZ = (sh::u01(h) - 0.5) * 0.55;
        double laneV = -0.2 - 0.85 * sh::u01(sh::hashu(h + 1u));
        double dir = sh::u01(sh::hashu(h + 2u)) < 0.45 ? -1.0 : 1.0;
        double spd = (0.08 + 0.25 * sh::u01(sh::hashu(h + 3u))) * dir;
        double spacing = 1.2 + 2.5 * sh::u01(sh::hashu(h + 4u));
        double L = 0.035 + 0.12 * sh::u01(sh::hashu(h + 5u)) * sh::u01(sh::hashu(h + 6u));
        double uu = u - spd * t;
        double cell0 = std::floor(uu / spacing);
        int nc = int(std::ceil(range / spacing)) + 1;
        for (int dc = -nc; dc <= nc; dc++) {
            double cell = cell0 + dc;
            uint32_t hc = sh::hash3i(int(cell), j, 11);
            if (sh::u01(hc) >= 0.75f) continue;
            double us = (cell + 0.5) * spacing + (sh::u01(sh::hashu(hc)) - 0.5) * (spacing - L * 1.5) + spd * t;
            D3 q = trenchToWorld(us, laneZ, laneV);
            if (len(q - p) > range) continue;
            int id = 1000 + j * 1000 + ((int(cell) % 1000) + 1000) % 1000;
            out.push_back({id, q, L, spd});
        }
    }
}

// ------------------------------------------------------------------ camera path check
// Frame-by-frame audit of the camera path for the single uncut shot: motion
// (speed, acceleration, jerk at key kinks, speed dips), image motion (pan in
// pixels per frame at 1080p, roll rate, fov), clearance to the static geometry
// (and the automatic lift that hides an intersection) and the distance to every
// ship. Problems are reported as time ranges.
struct PathRow {
    double t, x, y, z, lat, lon, alt, speed, acc, jerk, panPx, rollDeg, fov, clear, lift, shipGap;
    int shipId;
};
struct PathFlag { std::string kind; double t0, t1, worst; };

static double angleBetween(const D3& a, const D3& b) { return std::acos(std::clamp(dot(norm(a), norm(b)), -1.0, 1.0)); }

std::vector<PathRow> pathCheck(const Shot& shot, std::vector<PathFlag>& flags) {
    int n = int(std::round(shot.duration * shot.fps)) + 1;
    double h = 1.0 / shot.fps;
    std::vector<PathRow> rows(n);
    sh::Params P;
    for (int i = 0; i < n; i++) {
        double t = i * h;
        CamState c = shot.camera(t), cm = shot.camera(t - h), cp = shot.camera(t + h);
        PathRow& r = rows[i];
        r.t = t; r.x = c.pos.x; r.y = c.pos.y; r.z = c.pos.z;
        double rr = len(c.pos);
        r.lat = std::asin(c.pos.y / rr) * 180.0 / M_PI;
        r.lon = std::atan2(c.pos.z, c.pos.x) * 180.0 / M_PI;
        r.alt = rr - sh::SR;
        r.speed = len(cp.pos - cm.pos) / (2 * h);
        r.acc = len(cp.pos - c.pos * 2.0 + cm.pos) / (h * h);
        double pixA = 2.0 * std::tan(c.fov * 0.5 * M_PI / 180.0) / 1080.0;
        r.panPx = angleBetween(c.fwd, cp.fwd) / pixA;
        // roll: rotation of the image about the view axis between frames
        D3 upT = cp.up - cp.fwd * dot(cp.up, cp.fwd);
        D3 upP = c.up - cp.fwd * dot(c.up, cp.fwd);
        r.rollDeg = angleBetween(upT, upP) * 180.0 / M_PI;
        r.fov = c.fov;
        r.lift = i < int(shot.lift.size()) ? shot.lift[i] * 1000.0 : 0.0;
        // clearance to the static station (no traffic, no ships)
        r.clear = 99.0;
        if (rr < sh::BOUND_R) {
            fillParams(shot, t, 64, 64, 300, P);
            P.misc.w = 1.0f; P.misc.x = 0.0f;
            sh::U = P;
            sh::SInfo inf;
            r.clear = sh::sdScene(sh::vec3(float(c.pos.x), float(c.pos.y), float(c.pos.z)), 1e-4f, false, inf);
        }
        r.shipGap = 99.0; r.shipId = -1;
        for (size_t k = 0; k < shot.shipCount(); k++) {
            ShipState sst = shot.shipState(k, t);
            double g = len(sst.pos - c.pos) - 0.5 * sst.L;
            if (g < r.shipGap) { r.shipGap = g; r.shipId = int(k); }
        }
    }
    // jerk from the acceleration vectors of neighbouring frames
    for (int i = 1; i + 1 < n; i++) {
        CamState a = shot.camera((i - 2) * h), b = shot.camera((i - 1) * h), c = shot.camera(i * h), d = shot.camera((i + 1) * h);
        D3 j3 = (d.pos - c.pos * 3.0 + b.pos * 3.0 - a.pos) * (1.0 / (h * h * h));
        rows[i].jerk = len(j3);
    }
    // the path is held before the first and after the last key: no meaningful jerk there
    // (and the first/last second eases in and out on purpose)
    for (int i = 0; i < n; i++) if (rows[i].t < 1.0 || rows[i].t > shot.duration - 1.0) rows[i].jerk = 0.0;

    // ---- flags: contiguous runs of a condition
    auto run = [&](const std::string& kind, auto cond, auto worst) {
        int i = 0;
        while (i < n) {
            if (!cond(i)) { i++; continue; }
            int j = i; double w = worst(i);
            while (j + 1 < n && cond(j + 1)) { j++; w = std::max(w, worst(j)); }
            flags.push_back({kind, rows[i].t, rows[j].t, w});
            i = j + 1;
        }
    };
    run("Schiff zu nah (< 5 m)", [&](int i) { return rows[i].shipGap < 0.005; }, [&](int i) { return -rows[i].shipGap * 1000.0; });
    run("Hülle sehr nah (< 20 m)", [&](int i) { return rows[i].clear < 0.020; }, [&](int i) { return -rows[i].clear * 1000.0; });
    run("Pfad schneidet Geometrie (automatisch angehoben)", [&](int i) { return rows[i].lift > 1.0; }, [&](int i) { return rows[i].lift; });
    run("Schwenk > 40 px/Frame (Ruckeln bei 24 fps)", [&](int i) { return rows[i].panPx > 40.0; }, [&](int i) { return rows[i].panPx; });
    run("Rollen > 2°/Frame", [&](int i) { return rows[i].rollDeg > 2.0; }, [&](int i) { return rows[i].rollDeg; });
    // jerk spikes: far above the local level (kinks at keys); robust local median over +-2 s
    {
        int W = int(2.0 * shot.fps);
        std::vector<double> med(n);
        for (int i = 0; i < n; i++) {
            std::vector<double> v;
            for (int k = std::max(0, i - W); k <= std::min(n - 1, i + W); k++) v.push_back(rows[k].jerk);
            std::nth_element(v.begin(), v.begin() + v.size() / 2, v.end());
            med[i] = v[v.size() / 2];
        }
        run("Ruck-Spitze (Knick an einem Key)", [&](int i) {
            // relative to the local level and to the speed (a kink matters when it moves the image)
            return rows[i].jerk > 6.0 * med[i] + 1e-9 && rows[i].jerk > 4.0 * std::max(rows[i].speed, 0.01);
        }, [&](int i) { return rows[i].jerk / std::max(med[i], 1e-9); });
    }
    // speed dips: stop-and-go where a channel's tangent was zeroed at a key
    {
        int W = int(1.5 * shot.fps);
        run("Geschwindigkeitsdelle (Stocken)", [&](int i) {
            double mx = 0;
            for (int k = std::max(0, i - W); k <= std::min(n - 1, i + W); k++) mx = std::max(mx, rows[k].speed);
            bool lmin = i > 0 && i + 1 < n && rows[i].speed <= rows[i - 1].speed && rows[i].speed <= rows[i + 1].speed;
            // the first and last second ease in/out on purpose
            if (rows[i].t < 1.0 || rows[i].t > shot.duration - 1.0) return false;
            return mx > 0.02 && rows[i].speed < 0.55 * mx && (lmin || rows[i].speed < 0.4 * mx);
        }, [&](int i) {
            double mx = 0;
            for (int k = std::max(0, i - W); k <= std::min(n - 1, i + W); k++) mx = std::max(mx, rows[k].speed);
            return rows[i].speed / mx;
        });
    }
    return rows;
}

void writePathCheck(const std::string& path, const Shot& shot, const std::vector<PathRow>& rows, const std::vector<PathFlag>& flags) {
    FILE* f = std::fopen(path.c_str(), "w");
    if (!f) throw std::runtime_error("cannot write " + path);
    std::fprintf(f, "t,x,y,z,lat,lon,alt,speed,acc,jerk,panpx,rolldeg,fov,clear,lift,shipgap,shipid\n");
    for (const auto& r : rows)
        std::fprintf(f, "%.4f,%.4f,%.4f,%.4f,%.5f,%.5f,%.5f,%.5f,%.5f,%.4f,%.2f,%.3f,%.2f,%.5f,%.1f,%.5f,%d\n",
                     r.t, r.x, r.y, r.z, r.lat, r.lon, r.alt, r.speed, r.acc, r.jerk, r.panPx, r.rollDeg, r.fov, r.clear, r.lift, r.shipGap, r.shipId);
    std::fclose(f);
    std::string fp = path + ".flags";
    f = std::fopen(fp.c_str(), "w");
    if (f) {
        for (const auto& fl : flags) std::fprintf(f, "%.3f\t%.3f\t%.3f\t%s\n", fl.t0, fl.t1, fl.worst, fl.kind.c_str());
        std::fclose(f);
    }
    (void)shot;
}

struct Renderer {
    Options o;
    Shot shot;
    VkCompute* gpu = nullptr;

    void initGPU(int maxW, int maxH) {
        if (gpu) return;
        gpu = new VkCompute();
        gpu->init(o.spv, size_t(maxW) * maxH, sizeof(sh::Params));
        std::fprintf(stderr, "[ksr] GPU: %s\n", gpu->deviceName.c_str());
    }

    // render one frame at time t, returns seconds spent in the raymarch
    // adaptive motion blur: number of sub-frames from the estimated image motion
    int motionSamples(double t, int h) const {
        if (o.mblur <= 1) return 1;
        double shutter = 0.5 / shot.fps;  // 180 degrees
        CamState a = shot.camera(t - shutter * 0.5), b = shot.camera(t + shutter * 0.5);
        double pixA = 2.0 * std::tan(a.fov * 0.5 * M_PI / 180.0) / h;
        double alt = len(a.pos) - 80.0;
        double dist = alt < 0.05 ? 0.25 : std::max(alt, 0.05);
        double ang = len(b.pos - a.pos) / dist + std::acos(std::clamp(dot(a.fwd, b.fwd), -1.0, 1.0));
        double px = ang / pixA;
        int n = std::clamp(int(std::ceil(px / 6.0)), 1, o.mblur);
        // hero ships sweeping past close to the camera: their own screen motion
        // (relative to the camera) decides, up to twice the usual cap
        for (size_t i = 0; i < shot.shipCount(); i++) {
            ShipState sa = shot.shipState(i, t - shutter * 0.5), sb = shot.shipState(i, t + shutter * 0.5);
            D3 ra = sa.pos - a.pos, rb = sb.pos - b.pos;
            double da = len(ra);
            if (da > sa.L * 40.0) continue;
            double size = sa.L / std::max(da, 1e-4) / pixA;   // projected length [px]
            if (size < 8.0) continue;
            // apparent motion of the ship's centre in the camera frame
            auto proj = [](const CamState& c, const D3& r) { double z = std::max(dot(r, c.fwd), 1e-4); return std::make_pair(dot(r, c.right) / z, dot(r, c.up) / z); };
            if (dot(ra, a.fwd) < 0.0 && dot(rb, b.fwd) < 0.0) continue;
            auto pa = proj(a, ra), pb = proj(b, rb);
            double mv = std::hypot(pb.first - pa.first, pb.second - pa.second) / pixA;
            n = std::max(n, std::clamp(int(std::ceil(std::min(mv, 4000.0) / 10.0)), 1, 2 * o.mblur));
        }
        return n;
    }

    // Samples per pixel: at least o.spp, more where the image moves fast
    // (motionSamples). Every sample has its own time inside the 180-degree
    // shutter (motion blur everywhere, not only on fast moves) and its own
    // sub-pixel offset from the R2 sequence, rotated per pixel in the kernel.
    double frame(double t, int w, int h, const std::string& backend, Image& img, CamState& cam) {
        int N = std::max(o.spp, motionSamples(t, h));
        if (N > 1) {
            double shutter = o.mblur > 1 || o.spp > 1 ? 0.5 / shot.fps : 0.0;
            Image acc, sub;
            CamState c;
            double sec = 0;
            for (int i = 0; i < N; i++) {
                double ti = t + ((i + 0.5) / N - 0.5) * shutter;
                jit = sh::vec4(float(std::fmod(0.5 + i * 0.7548776662466927, 1.0)), float(std::fmod(0.5 + i * 0.5698402909980532, 1.0)), float(i), float(N));
                sec += frameSingle(ti, w, h, backend, sub, c);
                if (i == 0) { acc = sub; for (size_t k = 3; k < acc.px.size(); k += 4) acc.px[k] = 1e12f; }
                else for (size_t k = 0; k < acc.px.size(); k += 4) { acc.px[k] += sub.px[k]; acc.px[k + 1] += sub.px[k + 1]; acc.px[k + 2] += sub.px[k + 2]; }
                for (size_t k = 3; k < acc.px.size(); k += 4) acc.px[k] = std::min(acc.px[k], sub.px[k]);
            }
            float inv = 1.0f / N;
            for (size_t k = 0; k < acc.px.size(); k += 4) { acc.px[k] *= inv; acc.px[k + 1] *= inv; acc.px[k + 2] *= inv; }
            img = std::move(acc);
            sh::Params P;
            fillParams(shot, t, w, h, o.steps, P, &cam);
            lastSamples = N;
            jit = sh::vec4(0.0f, 0.0f, 0.0f, 1.0f);
            return sec;
        }
        lastSamples = 1;
        jit = sh::vec4(0.0f, 0.0f, 0.0f, 1.0f);
        return frameSingle(t, w, h, backend, img, cam);
    }
    int lastSamples = 1;
    sh::vec4 jit = sh::vec4(0.0f, 0.0f, 0.0f, 1.0f);

    double frameSingle(double t, int w, int h, const std::string& backend, Image& img, CamState& cam) {
        sh::Params P;
        fillParams(shot, t, w, h, o.steps, P, &cam);
        P.jit = jit;
        auto t0 = Clock::now();
        if (backend == "gpu") {
            initGPU(std::max({w, o.w, 1920}), std::max({h, o.h, 1080}));
            img.w = w; img.h = h;
            img.px.assign(size_t(w) * h * 4, 0.0f);
            gpu->render(&P, &P.camFwd.w, w, h, o.strip, img.px.data());
        } else {
            renderCPU(P, w, h, o.threads, img);
        }
        return std::chrono::duration<double>(Clock::now() - t0).count();
    }

    std::vector<uint8_t> finish(double t, Image& img, const CamState& cam, int frameIndex) {
        std::vector<Sprite> sp;
        gatherSprites(shot, t, sp);
        drawSprites(sp, cam, std::tan(cam.fov * 0.5 * M_PI / 180.0), img);
        return postProcess(img, frameIndex);
    }
};

static void usage() {
    std::puts(
        "ksr <mode> [options]\n"
        "modes:\n"
        "  render   render frames [--start N --end N] into --out DIR (skips existing frames)\n"
        "  still    render one frame at --t SECONDS into --out FILE.ppm\n"
        "  bench    time frames at --times a,b,c (backend cpu, gpu or both)\n"
        "  camdump  write per-frame camera CSV to --out FILE\n"
        "  shipdump write every audible ship per frame (for the sound mix) to --out FILE\n"
        "  pathcheck audit the camera path (motion, pan, clearance, ships) -> --out FILE.csv (+ .flags)\n"
        "  viewer   line protocol on stdin for scripts/pathedit.py (load/frame/interp/check/quit)\n"
        "options: --shot FILE --w W --h H --threads N --backend cpu|gpu|both --steps N\n"
        "         --strip ROWS --spv FILE --step N --mblur MAXSUB --spp N --taa --overwrite");
}

int main(int argc, char** argv) {
    Options o;
    if (argc < 2) { usage(); return 1; }
    o.mode = argv[1];
    for (int i = 2; i < argc; i++) {
        std::string a = argv[i];
        auto next = [&]() -> std::string { if (i + 1 >= argc) throw std::runtime_error("missing value for " + a); return argv[++i]; };
        if (a == "--shot") o.shot = next();
        else if (a == "--out") o.out = next();
        else if (a == "--backend") o.backend = next();
        else if (a == "--spv") o.spv = next();
        else if (a == "--w") o.w = std::stoi(next());
        else if (a == "--h") o.h = std::stoi(next());
        else if (a == "--threads") o.threads = std::stoi(next());
        else if (a == "--start") o.start = std::stoi(next());
        else if (a == "--end") o.end = std::stoi(next());
        else if (a == "--steps") o.steps = std::stoi(next());
        else if (a == "--strip") o.strip = std::stoi(next());
        else if (a == "--step") o.step = std::max(1, std::stoi(next()));
        else if (a == "--mblur") o.mblur = std::clamp(std::stoi(next()), 1, 8);
        else if (a == "--spp") o.spp = std::clamp(std::stoi(next()), 1, 16);
        else if (a == "--taa") o.taa = true;
        else if (a == "--t") o.t = std::stod(next());
        else if (a == "--overwrite") o.overwrite = true;
        else if (a == "--times") {
            std::string s = next();
            size_t p = 0;
            while (p < s.size()) { size_t q = s.find(',', p); if (q == std::string::npos) q = s.size(); o.times.push_back(std::stod(s.substr(p, q - p))); p = q + 1; }
        } else { std::fprintf(stderr, "unknown option %s\n", a.c_str()); usage(); return 1; }
    }
    o.threads = std::clamp(o.threads, 1, 10);  // house rule: at most 10 threads
    try {
        Renderer R;
        R.o = o;
        R.shot.load(o.shot);
        computeClearance(R.shot, o.steps);
        int nFrames = int(std::round(R.shot.duration * R.shot.fps));
        if (o.mode == "render") {
            fs::create_directories(o.out);
            int end = o.end < 0 ? nFrames : std::min(o.end, nFrames);
            std::thread writer;
            auto t0 = Clock::now();
            int done = 0;
            TaaState hist;
            const float taaAlpha = 0.25f;
            // one frame through the temporal filter; keeps the filtered result as history
            auto filtered = [&](int f, Image& img, CamState& cam) {
                double sec = R.frame(f / R.shot.fps, o.w, o.h, o.backend, img, cam);
                if (o.taa) {
                    if (hist.frame == f - o.step) temporalFilter(img, cam, hist, taaAlpha);
                    hist.img = img; hist.cam = cam; hist.frame = f;
                }
                return sec;
            };
            for (int f = o.start; f < end; f += o.step) {
                char name[64];
                std::snprintf(name, sizeof name, "f%05d.ppm", f);
                std::string path = (fs::path(o.out) / name).string();
                if (!o.overwrite && fs::exists(path)) continue;
                double t = f / R.shot.fps;
                // (re)start of a run or a gap: build the history from a few
                // lead-in frames that are not written
                if (o.taa && hist.frame != f - o.step) {
                    for (int k = 4; k >= 1; k--) {
                        int fw = f - k * o.step;
                        if (fw < 0) continue;
                        Image wi; CamState wc;
                        filtered(fw, wi, wc);
                    }
                }
                auto img = std::make_shared<Image>();
                CamState cam;
                double sec = filtered(f, *img, cam);
                if (writer.joinable()) writer.join();  // post of previous frame overlaps this render
                writer = std::thread([&R, img, cam, t, f, path, w = o.w, h = o.h]() {
                    auto rgb = R.finish(t, *img, cam, f);
                    writePPM(path, rgb, w, h);
                });
                done++;
                double el = std::chrono::duration<double>(Clock::now() - t0).count();
                std::printf("frame %d t=%.2f march %.2fs spp %d avg %.2fs/frame\n", f, t, sec, R.lastSamples, el / done);
                std::fflush(stdout);
            }
            if (writer.joinable()) writer.join();
        } else if (o.mode == "still") {
            Image img; CamState cam;
            double sec = R.frame(o.t, o.w, o.h, o.backend, img, cam);
            auto rgb = R.finish(o.t, img, cam, int(o.t * 24));
            writePPM(o.out, rgb, o.w, o.h);
            std::printf("still t=%.2f %dx%d %s %.2fs\n", o.t, o.w, o.h, o.backend.c_str(), sec);
        } else if (o.mode == "bench") {
            std::vector<std::string> bes;
            if (o.backend == "both") bes = {"cpu", "gpu"}; else bes = {o.backend};
            for (const auto& be : bes) {
                for (double t : o.times) {
                    Image img; CamState cam;
                    if (be == "gpu") R.frame(t, 64, 64, be, img, cam);  // warm-up / pipeline compile
                    double sec = R.frame(t, o.w, o.h, be, img, cam);
                    if (std::getenv("KSR_DEBUG")) {
                        double sum = 0; int nan = 0; float mx = -1e30f, mn = 1e30f;
                        for (size_t i = 0; i < img.px.size(); i += 4) { float v = img.px[i]; if (!std::isfinite(v)) nan++; else { sum += v; mx = std::max(mx, v); mn = std::min(mn, v);} }
                        std::printf("debug: mean %.4f min %.4f max %.4f nonfinite %d depth0 %.3f\n", sum / (img.px.size() / 4), mn, mx, nan, img.px[3]);
                    }
                    std::printf("bench backend=%s t=%.2f %dx%d %.3f s/frame\n", be.c_str(), t, o.w, o.h, sec);
                    std::fflush(stdout);
                    if (!o.out.empty() && o.out != "out") {
                        auto rgb = R.finish(t, img, cam, 0);
                        char name[128];
                        std::snprintf(name, sizeof name, "%s_%s_t%06.2f.ppm", o.out.c_str(), be.c_str(), t);
                        writePPM(name, rgb, o.w, o.h);
                    }
                }
            }
        } else if (o.mode == "camdump") {
            FILE* f = std::fopen(o.out.c_str(), "w");
            std::fprintf(f, "frame,t,x,y,z,speed,alt_surface,fov,lift,msamples,bridge,shipdist,herodist,herolen,heroclose,heropan,herothr,trench,tz,depth,latright,bridgeseed\n");
            D3 prev = R.shot.camera(0).pos;
            double prevBridge = -1e9;
            for (int i = 0; i < nFrames; i++) {
                double t = i / R.shot.fps;
                CamState c = R.shot.camera(t);
                double sp = i == 0 ? 0 : len(c.pos - prev) * R.shot.fps;
                // bridge pass: same cell hash as the kernel (bridges every 3.1 km of trench arc, 70 % present)
                int bridge = 0, bridgeSeed = 0;
                {
                    double r = len(c.pos), lat = std::asin(c.pos.y / r), lon = std::atan2(c.pos.z, c.pos.x);
                    double u = lon * sh::SR, y = r - sh::SR;
                    if (std::fabs(lat * sh::SR) < sh::TR_HW && y < 0.1) {
                        double bc = std::floor(u / 3.1);
                        double centre = (bc + 0.5) * 3.1;
                        bool present = sh::u01(sh::hash3i(int(bc), 3, 99)) < 0.7f;
                        D3 pp = prev;
                        double up = std::atan2(pp.z, pp.x) * sh::SR;
                        if (present && ((up < centre && u >= centre) || (up > centre && u <= centre)) && centre != prevBridge) { bridge = 1; prevBridge = centre; bridgeSeed = int(bc); }
                    }
                }
                // nearest trench-traffic ship (mirrors trenchTraffic in the kernel)
                double shipDist = 99.0;
                {
                    double r = len(c.pos), lat = std::asin(c.pos.y / r), lon = std::atan2(c.pos.z, c.pos.x);
                    double u = lon * sh::SR, y = r - sh::SR, tz = lat * sh::SR;
                    if (std::fabs(tz) < sh::TR_HW && y < 0.1) {
                        for (int j = 0; j < 7; j++) {
                            uint32_t h = sh::hash3i(j, 77, 5);
                            double laneZ = (sh::u01(h) - 0.5) * 0.55;
                            double laneV = -0.2 - 0.85 * sh::u01(sh::hashu(h + 1u));
                            double dir = sh::u01(sh::hashu(h + 2u)) < 0.45 ? -1.0 : 1.0;
                            double spd = (0.08 + 0.25 * sh::u01(sh::hashu(h + 3u))) * dir;
                            double spacing = 1.2 + 2.5 * sh::u01(sh::hashu(h + 4u));
                            double L = 0.035 + 0.12 * sh::u01(sh::hashu(h + 5u)) * sh::u01(sh::hashu(h + 6u));
                            double uu = u - spd * t;
                            double cell0 = std::floor(uu / spacing);
                            for (int dc = -1; dc <= 1; dc++) {
                                double cell = cell0 + dc;
                                uint32_t hc = sh::hash3i(int(cell), j, 11);
                                if (sh::u01(hc) >= 0.75f) continue;
                                double lx = uu - (cell + 0.5) * spacing - (sh::u01(sh::hashu(hc)) - 0.5) * (spacing - L * 1.5);
                                double dd = std::sqrt(lx * lx + (tz - laneZ) * (tz - laneZ) + (y - laneV) * (y - laneV));
                                shipDist = std::min(shipDist, dd);
                            }
                        }
                    }
                }
                // loudest hero ship: largest length/distance; closing speed > 0 = approaching
                double hd = 99.0, hl = 0.0, hc = 0.0, hp = 0.0, ht = 0.0, best = 0.0;
                {
                    CamState c2 = R.shot.camera(t + 0.02);
                    D3 cv = (c2.pos - c.pos) * 50.0;
                    for (size_t k = 0; k < R.shot.shipCount(); k++) {
                        ShipState s = R.shot.shipState(k, t);
                        D3 r = s.pos - c.pos;
                        double d = std::max(len(r) - 0.35 * s.L, 0.002);
                        double loud = s.L / d;
                        if (loud <= best) continue;
                        best = loud;
                        hd = d; hl = s.L; ht = s.thr;
                        hc = -dot(s.vel - cv, r) / len(r);
                        hp = dot(r, c.right) / len(r);
                    }
                }
                prev = c.pos;
                // position in the trench: lateral offset tz [km] (walls at +-TR_HW), depth
                // below the rim, and which side +tz is on screen (latright > 0: right)
                int inTr = 0; double tzc = 0, depth = 0, latRight = 0;
                {
                    double r = len(c.pos), lat = std::asin(c.pos.y / r), lon = std::atan2(c.pos.z, c.pos.x);
                    tzc = lat * sh::SR; depth = -(r - sh::SR);
                    inTr = std::fabs(tzc) < sh::TR_HW && depth > -0.05 ? 1 : 0;
                    D3 eLat(-std::sin(lat) * std::cos(lon), std::cos(lat), -std::sin(lat) * std::sin(lon));
                    latRight = dot(c.right, eLat);
                }
                std::fprintf(f, "%d,%.4f,%.4f,%.4f,%.4f,%.5f,%.5f,%.3f,%.4f,%d,%d,%.4f,%.4f,%.4f,%.4f,%.3f,%.2f,%d,%.4f,%.4f,%.3f,%d\n", i, t, c.pos.x, c.pos.y, c.pos.z, sp, len(c.pos) - 80.0, c.fov, i < int(R.shot.lift.size()) ? R.shot.lift[i] : 0.0, R.motionSamples(t, o.h), bridge, shipDist, hd, hl, hc, hp, ht, inTr, tzc, depth, latRight, bridgeSeed);
            }
            std::fclose(f);
        } else if (o.mode == "shipdump") {
            // every audible ship per frame: hero/legacy ships and trench traffic.
            // az: angle from the view axis (+ = right), el: + = up, close: km/s (+ = approaching)
            FILE* f = std::fopen(o.out.c_str(), "w");
            std::fprintf(f, "frame,t,id,cls,L,dist,close,az,el,thr\n");
            std::vector<TrafficShip> tr, tr2;
            const double dt = 0.01;
            for (int i = 0; i < nFrames; i++) {
                double t = i / R.shot.fps;
                CamState c = R.shot.camera(t), c2 = R.shot.camera(t + dt);
                auto emit = [&](int id, double cls, double L, const D3& p, const D3& p2, double thr) {
                    D3 r = p - c.pos, r2 = p2 - c2.pos;
                    double d = len(r);
                    double close = -(len(r2) - d) / dt;
                    double az = std::atan2(dot(r, c.right), dot(r, c.fwd));
                    double el = std::atan2(dot(r, c.up), std::hypot(dot(r, c.right), dot(r, c.fwd)));
                    std::fprintf(f, "%d,%.4f,%d,%.0f,%.4f,%.5f,%.4f,%.4f,%.4f,%.2f\n", i, t, id, cls, L, d, close, az, el, thr);
                };
                for (size_t k = 0; k < R.shot.shipCount(); k++) {
                    ShipState s = R.shot.shipState(k, t), s2 = R.shot.shipState(k, t + dt);
                    double d = len(s.pos - c.pos);
                    if (d > 150.0 * s.L) continue;
                    emit(int(k), s.cls, s.L, s.pos, s2.pos, s.thr);
                }
                trafficShips(t, c.pos, 1.6, tr);
                trafficShips(t + dt, c2.pos, 2.0, tr2);
                for (const auto& a : tr) {
                    D3 p2 = a.pos;
                    for (const auto& b : tr2) if (b.id == a.id) { p2 = b.pos; break; }
                    emit(a.id, 0.0, a.L, a.pos, p2, 0.7);
                }
            }
            std::fclose(f);
        } else if (o.mode == "pathcheck") {
            std::vector<PathFlag> flags;
            auto rows = pathCheck(R.shot, flags);
            writePathCheck(o.out, R.shot, rows, flags);
            double mxs = 0, mxp = 0; for (auto& r : rows) { mxs = std::max(mxs, r.speed); mxp = std::max(mxp, r.panPx); }
            std::printf("pathcheck: %zu frames, max speed %.2f km/s, max pan %.1f px/frame (1080p), %zu flags\n", rows.size(), mxs, mxp, flags.size());
            for (const auto& fl : flags) std::printf("  %7.2f – %7.2f s  %-48s (%.2f)\n", fl.t0, fl.t1, fl.kind.c_str(), fl.worst);
        } else if (o.mode == "viewer") {
            // line protocol on stdin for scripts/pathedit.py; images go to stdout as
            // "img W H\n" + raw RGB, everything else is one text line
            char buf[4096];
            while (std::fgets(buf, sizeof buf, stdin)) {
                std::istringstream ss(buf);
                std::string cmd; ss >> cmd;
                try {
                    if (cmd == "load") {
                        std::string path; ss >> path;
                        Shot ns; ns.load(path);
                        R.shot = ns;
                        computeClearance(R.shot, o.steps);
                        std::printf("ok %.3f %zu\n", R.shot.duration, R.shot.keys.size());
                    } else if (cmd == "frame") {
                        double t; int w, h; ss >> t >> w >> h;
                        w = std::clamp(w, 16, 1920); h = std::clamp(h, 16, 1080);
                        Image img; CamState cam;
                        R.frame(t, w, h, o.backend, img, cam);
                        auto rgb = R.finish(t, img, cam, int(t * 24));
                        std::printf("img %d %d\n", w, h);
                        std::fwrite(rgb.data(), 1, rgb.size(), stdout);
                    } else if (cmd == "interp") {
                        double t; ss >> t;
                        double v[9]; R.shot.interpRaw(t, v);  // key values (before smoothing), for inserting a key
                        std::printf("vals %.4f %.5f %.5f %.5f %.5f %.5f %.5f %.3f %.3f %.3f\n", t, v[0], v[1], std::exp(v[2]), v[3], v[4], std::exp(v[5]) - ALT_REF, v[6], v[7], v[8]);
                    } else if (cmd == "check") {
                        std::string path; ss >> path;
                        std::vector<PathFlag> flags;
                        auto rows = pathCheck(R.shot, flags);
                        writePathCheck(path, R.shot, rows, flags);
                        std::printf("ok %zu %zu\n", rows.size(), flags.size());
                    } else if (cmd == "quit") {
                        break;
                    } else {
                        std::printf("err unknown command\n");
                    }
                } catch (const std::exception& e) {
                    std::printf("err %s\n", e.what());
                }
                std::fflush(stdout);
            }
        } else {
            usage();
            return 1;
        }
        delete R.gpu;
    } catch (const std::exception& e) {
        std::fprintf(stderr, "error: %s\n", e.what());
        return 2;
    }
    return 0;
}
