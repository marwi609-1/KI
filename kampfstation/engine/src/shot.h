// Shot description: camera keyframes, events, hero ships. Loaded from a
// plain-text data file (scene/shot.txt) so timing can change without code.
#pragma once
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <fstream>
#include <map>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

struct D3 {
    double x = 0, y = 0, z = 0;
    D3() {}
    D3(double a, double b, double c) : x(a), y(b), z(c) {}
    D3 operator+(const D3& o) const { return {x + o.x, y + o.y, z + o.z}; }
    D3 operator-(const D3& o) const { return {x - o.x, y - o.y, z - o.z}; }
    D3 operator*(double s) const { return {x * s, y * s, z * s}; }
};
inline double dot(const D3& a, const D3& b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
inline D3 cross(const D3& a, const D3& b) { return {a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x}; }
inline double len(const D3& a) { return std::sqrt(dot(a, a)); }
inline D3 norm(const D3& a) { return a * (1.0 / len(a)); }
inline D3 rotAxis(const D3& v, const D3& k, double a) {
    return v * std::cos(a) + cross(k, v) * std::sin(a) + k * (dot(k, v) * (1 - std::cos(a)));
}

static const double ALT_REF = 79.0;  // camera altitude in shot.txt = radius - 79 km (surface = 1.0, trench floor = 0.2)

inline D3 sph(double latDeg, double lonDeg, double alt) {
    double la = latDeg * M_PI / 180.0, lo = lonDeg * M_PI / 180.0;
    double r = ALT_REF + alt;
    return {r * std::cos(la) * std::cos(lo), r * std::sin(la), r * std::cos(la) * std::sin(lo)};
}

struct Key {
    double t;
    double v[9];  // lat lon log(alt) tlat tlon log(talt) fov roll upY
};

struct HeroShip {
    double t0;
    double lat, lon, alt;  // start position
    double ve, vn, vu;     // velocity east/north/up [km/s]
    double length;
    int cls;
    bool camRel = false;  // shipcam: lat/lon/alt = right/up/forward [km] and ve/vn/vu = velocity in the camera frame at t0
};

// Keyframed hero ship (hero / hkey / wing in shot.txt). Path in station
// coordinates: lat/lon in degrees, y = radius - 80 km (0 = hull surface,
// -1.2 = trench floor). Catmull-Rom through the keys, linear beyond them.
// Wingmen copy a leader's path with an offset in the leader's frame.
struct HeroKey { double t, lat, lon, y, thr; };
struct HeroPath {
    std::string name;
    int cls = 2;
    double L = 0.05;
    int seed = 0;
    std::vector<HeroKey> keys;
    int leader = -1;          // index into heroes, for wingmen
    D3 off;                   // right, up, back [km] in the leader frame
};

// everything the renderer needs about one ship at one instant
struct ShipState {
    D3 pos, fwd, up, vel;
    double L = 0.05, thr = 1.0;
    int cls = 0;
};

struct CamState {
    D3 pos, fwd, right, up;
    double fov;  // vertical, degrees
};

struct Shot {
    std::vector<Key> keys;
    std::map<std::string, double> ev;
    std::vector<std::pair<double, double>> shake;
    std::vector<HeroShip> ships;
    std::vector<HeroPath> heroes;
    double duration = 150.0;
    double fps = 24.0;
    D3 sun = norm(D3(-0.6, -0.3, 0.74));
    double sunI = 3.0;
    double smoothSigma = 0.0;  // s, Gaussian smoothing of the camera curve ("smooth" in the shot file)
    std::vector<double> lift;  // per-frame radial camera lift [km], see computeClearance

    void load(const std::string& path) {
        std::ifstream f(path);
        if (!f) throw std::runtime_error("cannot open shot file " + path);
        std::string line;
        while (std::getline(f, line)) {
            auto h = line.find('#');
            if (h != std::string::npos) line = line.substr(0, h);
            std::istringstream ss(line);
            std::string kw;
            if (!(ss >> kw)) continue;
            if (kw == "key") {
                Key k;
                double a[10];
                for (double& x : a) ss >> x;
                k.t = a[0];
                k.v[0] = a[1]; k.v[1] = a[2]; k.v[2] = std::log(a[3]);
                k.v[3] = a[4]; k.v[4] = a[5]; k.v[5] = std::log(a[6] + ALT_REF);  // target: log radius
                k.v[6] = a[7]; k.v[7] = a[8]; k.v[8] = a[9];
                keys.push_back(k);
            } else if (kw == "event") {
                std::string n; double t; ss >> n >> t; ev[n] = t;
            } else if (kw == "duration") {
                ss >> duration;
            } else if (kw == "smooth") {
                ss >> smoothSigma;
            } else if (kw == "fps") {
                ss >> fps;
            } else if (kw == "shake") {
                double t, a; ss >> t >> a; shake.push_back({t, a});
            } else if (kw == "sun") {
                double x, y, z; ss >> x >> y >> z >> sunI; sun = norm(D3(x, y, z));
            } else if (kw == "ship" || kw == "shipcam") {
                HeroShip s;
                ss >> s.cls >> s.t0 >> s.lat >> s.lon >> s.alt >> s.ve >> s.vn >> s.vu >> s.length;
                s.camRel = kw == "shipcam";
                ships.push_back(s);
            } else if (kw == "hero") {
                HeroPath h;
                ss >> h.name >> h.cls >> h.L >> h.seed;
                heroes.push_back(h);
            } else if (kw == "hkey") {
                std::string n; HeroKey k; k.thr = 1.0;
                ss >> n >> k.t >> k.lat >> k.lon >> k.y;
                if (!(ss >> k.thr)) k.thr = 1.0;
                heroes.at(heroIndex(n)).keys.push_back(k);
            } else if (kw == "wing") {
                HeroPath h; std::string ld;
                ss >> h.name >> ld >> h.cls >> h.L >> h.seed >> h.off.x >> h.off.y >> h.off.z;
                h.leader = heroIndex(ld);
                heroes.push_back(h);
            }
        }
        if (keys.size() < 2) throw std::runtime_error("need at least two camera keys");
        std::stable_sort(keys.begin(), keys.end(), [](const Key& a, const Key& b) { return a.t < b.t; });
        for (size_t i = 1; i < keys.size(); i++)
            if (keys[i].t - keys[i - 1].t < 1e-3) throw std::runtime_error("two camera keys at the same time " + std::to_string(keys[i].t));
        for (auto& h : heroes) {
            std::sort(h.keys.begin(), h.keys.end(), [](const HeroKey& a, const HeroKey& b) { return a.t < b.t; });
            if (h.leader < 0 && h.keys.size() < 2) throw std::runtime_error("hero " + h.name + " needs at least two keys");
        }
    }

    int heroIndex(const std::string& n) const {
        for (size_t i = 0; i < heroes.size(); i++) if (heroes[i].name == n) return int(i);
        throw std::runtime_error("unknown hero ship " + n);
    }

    // Catmull-Rom over non-uniform keys in (lat, lon, y); linear beyond the ends
    D3 heroPathPos(const HeroPath& h, double t, double* thr = nullptr) const {
        const auto& K = h.keys;
        size_t n = K.size();
        auto val = [&](size_t k, int c) { return c == 0 ? K[k].lat : (c == 1 ? K[k].lon : (c == 2 ? K[k].y : K[k].thr)); };
        auto tang = [&](size_t k, int c) {
            if (k == 0) return (val(1, c) - val(0, c)) / (K[1].t - K[0].t);
            if (k == n - 1) return (val(n - 1, c) - val(n - 2, c)) / (K[n - 1].t - K[n - 2].t);
            return (val(k + 1, c) - val(k - 1, c)) / (K[k + 1].t - K[k - 1].t);
        };
        double v[4];
        if (t <= K[0].t || t >= K[n - 1].t) {
            size_t k = t <= K[0].t ? 0 : n - 1;
            for (int c = 0; c < 4; c++) v[c] = val(k, c) + (c < 3 ? tang(k, c) * (t - K[k].t) : 0.0);
        } else {
            size_t i = 0;
            while (i + 1 < n && K[i + 1].t < t) i++;
            double dt = K[i + 1].t - K[i].t, s = (t - K[i].t) / dt;
            double s2 = s * s, s3 = s2 * s;
            double h00 = 2 * s3 - 3 * s2 + 1, h10 = s3 - 2 * s2 + s, h01 = -2 * s3 + 3 * s2, h11 = s3 - s2;
            for (int c = 0; c < 3; c++) v[c] = h00 * val(i, c) + h10 * tang(i, c) * dt + h01 * val(i + 1, c) + h11 * tang(i + 1, c) * dt;
            v[3] = val(i, 3) + (val(i + 1, 3) - val(i, 3)) * s;
        }
        if (thr) *thr = v[3];
        double la = v[0] * M_PI / 180.0, lo = v[1] * M_PI / 180.0, r = 80.0 + v[2];
        return {r * std::cos(la) * std::cos(lo), r * std::sin(la), r * std::cos(la) * std::sin(lo)};
    }

    ShipState heroState(size_t i, double t) const {
        const HeroPath& h = heroes[i];
        ShipState st;
        st.L = h.L; st.cls = h.cls;
        auto wob = [&](double f, double ph) { return std::sin(t * f + ph + h.seed * 1.7) * 0.6 + std::sin(t * f * 2.31 + ph * 1.3 + h.seed) * 0.4; };
        if (h.leader >= 0) {
            ShipState ld = heroState(size_t(h.leader), t);
            D3 rt = cross(ld.fwd, ld.up);
            // station-keeping wobble: a few metres, slow
            double a = 0.004 + 0.02 * h.L;
            st.pos = ld.pos + rt * (h.off.x + a * wob(0.7, 0.0)) + ld.up * (h.off.y + a * wob(0.9, 2.0)) - ld.fwd * (h.off.z + a * 0.5 * wob(0.5, 4.0));
            st.fwd = ld.fwd; st.vel = ld.vel; st.thr = ld.thr;
            st.up = norm(rotAxis(ld.up, ld.fwd, 0.04 * wob(1.1, 1.0)));
            return st;
        }
        const double hd = 0.02, ha = 0.35;
        D3 p0 = heroPathPos(h, t, &st.thr);
        D3 vel = (heroPathPos(h, t + hd) - heroPathPos(h, t - hd)) * (0.5 / hd);
        D3 acc = (heroPathPos(h, t + ha) - p0 * 2.0 + heroPathPos(h, t - ha)) * (1.0 / (ha * ha));
        st.pos = p0;
        st.vel = vel;
        st.fwd = norm(vel);
        D3 radial = norm(p0);
        D3 rt = norm(cross(st.fwd, radial));
        D3 up = cross(rt, st.fwd);
        // bank into turns: lateral acceleration against an "effective gravity"
        double bank = std::atan2(dot(acc, rt), 0.06);
        bank = std::clamp(bank, -1.1, 1.1) + 0.03 * wob(0.8, 3.0);
        st.up = norm(rotAxis(up, st.fwd, bank));
        return st;
    }

    // all ships (legacy straight-line ships first, then the keyframed heroes)
    size_t shipCount() const { return ships.size() + heroes.size(); }
    ShipState shipState(size_t i, double t) const {
        if (i >= ships.size()) return heroState(i - ships.size(), t);
        ShipState st;
        ship(i, t, st.pos, st.fwd);
        st.L = ships[i].length; st.cls = ships[i].cls; st.thr = 1.0;
        D3 radial = norm(st.pos);
        D3 rt = norm(cross(st.fwd, radial));
        st.up = cross(rt, st.fwd);
        D3 p2, f2;
        ship(i, t + 0.05, p2, f2);
        st.vel = (p2 - st.pos) * 20.0;
        return st;
    }

    double event(const std::string& n, double def) const {
        auto it = ev.find(n);
        return it == ev.end() ? def : it->second;
    }

    // Hermite interpolation with finite-difference tangents over non-uniform time.
    // Camera channels at time t. The keyed curve (interpRaw) is a monotone
    // Hermite spline: C1, so its acceleration jumps at every key and the image
    // gives a small hitch there. With "smooth SIGMA" in the shot file the curve
    // is convolved with a Gaussian of SIGMA seconds: C-infinity, and since the
    // kernel is positive it keeps monotone stretches monotone and adds no overshoot.
    void interp(double t, double out[9]) const {
        if (smoothSigma <= 0) { interpRaw(t, out); return; }
        const int N = 12;  // samples per side, +-3 sigma
        double acc[9] = {0}, ws = 0;
        for (int k = -N; k <= N; k++) {
            double x = 3.0 * k / N;
            double w = std::exp(-0.5 * x * x);
            double v[9];
            interpRaw(t + x * smoothSigma, v);
            for (int c = 0; c < 9; c++) acc[c] += w * v[c];
            ws += w;
        }
        for (int c = 0; c < 9; c++) out[c] = acc[c] / ws;
    }

    void interpRaw(double t, double out[9]) const {
        size_t n = keys.size();
        if (t <= keys[0].t) { for (int c = 0; c < 9; c++) out[c] = keys[0].v[c]; return; }
        if (t >= keys[n - 1].t) { for (int c = 0; c < 9; c++) out[c] = keys[n - 1].v[c]; return; }
        size_t i = 0;
        while (i + 1 < n && keys[i + 1].t < t) i++;
        const Key& a = keys[i];
        const Key& b = keys[i + 1];
        double dt = b.t - a.t;
        double s = (t - a.t) / dt;
        double s2 = s * s, s3 = s2 * s;
        double h00 = 2 * s3 - 3 * s2 + 1, h10 = s3 - 2 * s2 + s, h01 = -2 * s3 + 3 * s2, h11 = s3 - s2;
        for (int c = 0; c < 9; c++) {
            auto tangent = [&](size_t k) {
                if (k == 0 || k == n - 1) return 0.0;
                double m = (keys[k + 1].v[c] - keys[k - 1].v[c]) / (keys[k + 1].t - keys[k - 1].t);
                // limit overshoot: monotone where neighbours agree in direction
                double d0 = keys[k].v[c] - keys[k - 1].v[c], d1 = keys[k + 1].v[c] - keys[k].v[c];
                if (d0 * d1 <= 0) return 0.0;
                return m;
            };
            double m0 = tangent(i) * dt, m1 = tangent(i + 1) * dt;
            out[c] = h00 * a.v[c] + h10 * m0 + h01 * b.v[c] + h11 * m1;
        }
    }

    double shakeAmp(double t) const {
        if (shake.empty()) return 0;
        if (t <= shake.front().first) return shake.front().second;
        for (size_t i = 0; i + 1 < shake.size(); i++)
            if (t <= shake[i + 1].first) {
                double s = (t - shake[i].first) / (shake[i + 1].first - shake[i].first);
                return shake[i].second + (shake[i + 1].second - shake[i].second) * s;
            }
        return shake.back().second;
    }

    CamState camera(double t) const {
        double v[9];
        interp(t, v);
        CamState c;
        c.pos = sph(v[0], v[1], std::exp(v[2]));
        if (!lift.empty()) {
            double fi = t * fps;
            int i0 = std::clamp(int(std::floor(fi)), 0, int(lift.size()) - 1);
            int i1 = std::min(i0 + 1, int(lift.size()) - 1);
            double fr = std::clamp(fi - i0, 0.0, 1.0);
            double l = lift[i0] * (1 - fr) + lift[i1] * fr;
            c.pos = c.pos + norm(c.pos) * l;
        }
        D3 tgt = sph(v[3], v[4], std::exp(v[5]) - ALT_REF);
        c.fwd = norm(tgt - c.pos);
        D3 radial = norm(c.pos);
        double uy = v[8];
        D3 upRef;
        if (uy >= 0) upRef = norm(radial * (1 - uy) + D3(0, 1, 0) * uy);
        else {  // negative: blend toward "outward, away from the station axis" (for looking up the axis)
            D3 hOut = norm(D3(c.pos.x, 0, c.pos.z));
            upRef = norm(radial * (1 + uy) + hOut * (-uy));
        }
        if (std::fabs(dot(upRef, c.fwd)) > 0.995) upRef = norm(cross(c.fwd, D3(1, 0, 0)));
        c.right = norm(cross(c.fwd, upRef));
        c.up = cross(c.right, c.fwd);
        // roll + procedural shake
        double roll = v[7] * M_PI / 180.0;
        double amp = shakeAmp(t) * M_PI / 180.0;
        auto wob = [](double x) { return std::sin(x) * 0.6 + std::sin(x * 2.37 + 1.3) * 0.3 + std::sin(x * 5.1 + 0.4) * 0.1; };
        double yaw = amp * wob(t * 9.0), pitch = amp * wob(t * 11.0 + 7.0);
        roll += amp * 0.5 * wob(t * 6.0 + 3.0);
        c.fwd = norm(rotAxis(c.fwd, c.up, yaw));
        c.right = norm(cross(c.fwd, c.up));
        c.fwd = norm(rotAxis(c.fwd, c.right, pitch));
        c.up = cross(c.right, c.fwd);
        c.right = rotAxis(c.right, c.fwd, roll);
        c.up = rotAxis(c.up, c.fwd, roll);
        c.fov = v[6];
        return c;
    }

    // hero ship state at time t (position, forward)
    bool ship(size_t i, double t, D3& pos, D3& fwd) const {
        const HeroShip& s = ships[i];
        if (s.camRel) {
            CamState c = camera(s.t0);
            D3 p0 = c.pos + c.right * s.lat + c.up * s.lon + c.fwd * s.alt;
            D3 vel = c.right * s.ve + c.up * s.vn + c.fwd * s.vu;
            pos = p0 + vel * (t - s.t0);
            fwd = norm(vel);
            return true;
        }
        D3 p0 = sph(s.lat, s.lon, s.alt);
        D3 up = norm(p0);
        D3 east = norm(cross(up, D3(0, 1, 0)));
        D3 north = cross(east, up);
        D3 vel = east * s.ve + north * s.vn + up * s.vu;
        double dt = t - s.t0;
        pos = p0 + vel * dt;
        fwd = norm(vel);
        return true;
    }
};
