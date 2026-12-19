// CPU instantiation of the shared scene kernel.
#pragma once
#include "glsl.h"

namespace sh {
struct Params {
#define P(T, n) T n;
#define A(T, n, c) T n[c];
#include "../shaders/params.inc"
#undef P
#undef A
};
inline Params U;
#include "../shaders/kernel.glsl"
}  // namespace sh
