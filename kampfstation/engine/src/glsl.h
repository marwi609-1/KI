// Minimal GLSL-compatible math layer so that engine/shaders/kernel.glsl
// compiles unchanged as C++ (CPU path) and as a Vulkan compute shader (GPU path).
#pragma once
#include <cmath>
#include <cstdint>
#include <type_traits>

namespace sh {

typedef unsigned int uint;

struct vec2 {
    float x, y;
    vec2() : x(0), y(0) {}
    explicit vec2(float s) : x(s), y(s) {}
    vec2(float a, float b) : x(a), y(b) {}
};
struct vec3 {
    float x, y, z;
    vec3() : x(0), y(0), z(0) {}
    explicit vec3(float s) : x(s), y(s), z(s) {}
    vec3(float a, float b, float c) : x(a), y(b), z(c) {}
};
struct vec4 {
    float x, y, z, w;
    vec4() : x(0), y(0), z(0), w(0) {}
    explicit vec4(float s) : x(s), y(s), z(s), w(s) {}
    vec4(float a, float b, float c, float d) : x(a), y(b), z(c), w(d) {}
    vec4(const vec3& v, float d) : x(v.x), y(v.y), z(v.z), w(d) {}
};

#define OP2(T, op)                                                                  \
    inline T operator op(const T& a, const T& b) { return T(a.x op b.x, a.y op b.y); } \
    inline T operator op(const T& a, float b) { return T(a.x op b, a.y op b); }        \
    inline T operator op(float a, const T& b) { return T(a op b.x, a op b.y); }
#define OP3(T, op)                                                                                 \
    inline T operator op(const T& a, const T& b) { return T(a.x op b.x, a.y op b.y, a.z op b.z); } \
    inline T operator op(const T& a, float b) { return T(a.x op b, a.y op b, a.z op b); }          \
    inline T operator op(float a, const T& b) { return T(a op b.x, a op b.y, a op b.z); }
OP2(vec2, +) OP2(vec2, -) OP2(vec2, *) OP2(vec2, /)
OP3(vec3, +) OP3(vec3, -) OP3(vec3, *) OP3(vec3, /)
#undef OP2
#undef OP3
inline vec3 operator-(const vec3& a) { return vec3(-a.x, -a.y, -a.z); }
inline vec2 operator-(const vec2& a) { return vec2(-a.x, -a.y); }
inline vec3& operator+=(vec3& a, const vec3& b) { a.x += b.x; a.y += b.y; a.z += b.z; return a; }
inline vec3& operator-=(vec3& a, const vec3& b) { a.x -= b.x; a.y -= b.y; a.z -= b.z; return a; }
inline vec3& operator*=(vec3& a, float b) { a.x *= b; a.y *= b; a.z *= b; return a; }
inline vec3& operator*=(vec3& a, const vec3& b) { a.x *= b.x; a.y *= b.y; a.z *= b.z; return a; }
inline vec2& operator+=(vec2& a, const vec2& b) { a.x += b.x; a.y += b.y; return a; }

inline float dot(const vec2& a, const vec2& b) { return a.x * b.x + a.y * b.y; }
inline float dot(const vec3& a, const vec3& b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
inline vec3 cross(const vec3& a, const vec3& b) {
    return vec3(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
}
inline float length(const vec2& a) { return std::sqrt(dot(a, a)); }
inline float length(const vec3& a) { return std::sqrt(dot(a, a)); }
inline vec3 normalize(const vec3& a) { return a * (1.0f / length(a)); }
inline vec2 normalize(const vec2& a) { return a * (1.0f / length(a)); }

template <class A, class B> requires(std::is_arithmetic_v<A> && std::is_arithmetic_v<B>)
inline float min(A a, B b) { return float(a) < float(b) ? float(a) : float(b); }
template <class A, class B> requires(std::is_arithmetic_v<A> && std::is_arithmetic_v<B>)
inline float max(A a, B b) { return float(a) > float(b) ? float(a) : float(b); }
inline vec2 max(const vec2& a, float b) { return vec2(max(a.x, b), max(a.y, b)); }
inline vec3 max(const vec3& a, float b) { return vec3(max(a.x, b), max(a.y, b), max(a.z, b)); }
inline vec3 min(const vec3& a, float b) { return vec3(min(a.x, b), min(a.y, b), min(a.z, b)); }
inline vec3 max(const vec3& a, const vec3& b) { return vec3(max(a.x, b.x), max(a.y, b.y), max(a.z, b.z)); }
inline vec3 min(const vec3& a, const vec3& b) { return vec3(min(a.x, b.x), min(a.y, b.y), min(a.z, b.z)); }
template <class X, class A, class B> requires(std::is_arithmetic_v<X> && std::is_arithmetic_v<A> && std::is_arithmetic_v<B>)
inline float clamp(X x, A a, B b) { float v = float(x); return v < float(a) ? float(a) : (v > float(b) ? float(b) : v); }
inline vec3 clamp(const vec3& v, float a, float b) { return vec3(clamp(v.x, a, b), clamp(v.y, a, b), clamp(v.z, a, b)); }
template <class A> requires(std::is_arithmetic_v<A>)
inline float abs(A x) { return std::fabs(float(x)); }
inline vec2 abs(const vec2& v) { return vec2(std::fabs(v.x), std::fabs(v.y)); }
inline vec3 abs(const vec3& v) { return vec3(std::fabs(v.x), std::fabs(v.y), std::fabs(v.z)); }
inline float floor(float x) { return std::floor(x); }
inline vec3 floor(const vec3& v) { return vec3(std::floor(v.x), std::floor(v.y), std::floor(v.z)); }
inline float fract(float x) { return x - std::floor(x); }
inline vec3 fract(const vec3& v) { return v - floor(v); }
inline float mod(float x, float y) { return x - y * std::floor(x / y); }
inline float sign(float x) { return x > 0.0f ? 1.0f : (x < 0.0f ? -1.0f : 0.0f); }
inline float sqrt(float x) { return std::sqrt(x); }
inline float sin(float x) { return std::sin(x); }
inline float cos(float x) { return std::cos(x); }
inline float tan(float x) { return std::tan(x); }
inline float asin(float x) { return std::asin(x); }
inline float acos(float x) { return std::acos(x); }
inline float atan(float y, float x) { return std::atan2(y, x); }
inline float exp(float x) { return std::exp(x); }
inline float log(float x) { return std::log(x); }
inline float log2(float x) { return std::log2(x); }
inline float exp2(float x) { return std::exp2(x); }
inline float pow(float x, float y) { return std::pow(x, y); }
inline vec3 pow(const vec3& v, float y) { return vec3(std::pow(v.x, y), std::pow(v.y, y), std::pow(v.z, y)); }
inline vec3 exp(const vec3& v) { return vec3(std::exp(v.x), std::exp(v.y), std::exp(v.z)); }
inline float mix(float a, float b, float t) { return a + (b - a) * t; }
inline vec3 mix(const vec3& a, const vec3& b, float t) { return a + (b - a) * t; }
inline float step(float e, float x) { return x < e ? 0.0f : 1.0f; }
inline float smoothstep(float a, float b, float x) {
    float t = clamp((x - a) / (b - a), 0.0f, 1.0f);
    return t * t * (3.0f - 2.0f * t);
}
inline vec3 reflect(const vec3& i, const vec3& n) { return i - 2.0f * dot(n, i) * n; }
inline vec3 xyz(const vec4& v) { return vec3(v.x, v.y, v.z); }

}  // namespace sh

#define INOUT(T) T&
#define OUT(T) T&
#define KCONST static const
#define KGLOBAL static thread_local
