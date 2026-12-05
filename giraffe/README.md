# Walking Giraffe (Three.js)

A procedurally sculpted, skinned giraffe that walks across a savanna.
No server, no build step: **open `index.html` directly in a browser** (Chrome, Edge, Firefox, Safari; WebGL 2 required).

## Controls

| Input | Action |
|---|---|
| Drag / scroll / right-drag | Orbit / zoom / pan |
| `Space` | Pause |
| `1`–`7` | Camera presets (¾, side, front, rear, low, legs, head) |
| `F` | Toggle camera follow |
| Speed slider | 0.6–2.2 m/s; stride length, cadence and duty factor adapt |
| Time slider | Slow motion down to 0.1× |

URL options: `?q=low|medium|high` (mesh resolution, default `medium`), `?cam=side` (start camera).

## How it works

Nothing is downloaded or hand-modelled; everything is generated at load time (~1–2 s).

- **Anatomy (`src/anatomy.js`)** – a skeleton of 39 bones (7 cervical, 6 caudal, scapula/humerus/radius/cannon/pastern/hoof per foreleg, femur/tibia/cannon/pastern/hoof per hind leg) and ~110 soft-tissue primitives (ellipsoids and tapered elliptic capsules) placed on it: barrel, withers, scapular ridge, deltoid and triceps, thigh and hamstrings, gaskin, Achilles tendon, flexor tendons behind the cannons, fetlocks, cloven hooves, mane, ossicones with tufts, tail switch.
- **Meshing (`src/sdf.js`)** – the primitives are blended with smooth-min into a signed distance field, sampled only near the surface on a sparse brick grid and polygonised with surface nets; vertices are projected back onto the iso-surface and normals come from the field gradient.
- **Skinning** – each vertex is "owned" by nearby primitives via a softmax of their distances; their bone weights (and material channels: hoof, dark hair, mane, nose, pattern scale) blend accordingly and are Laplacian-smoothed. Ambient occlusion is baked from the same distance field.
- **Coat (`src/material.js`)** – a reticulated pattern from a two-pass 3D Voronoi (exact border distance) with domain warping, evaluated in rest-pose space so it sticks to the skin. Patch size varies by body region using blended frequency levels (avoids shearing), fades on the lower legs and belly; plus a pale muzzle, dark lips/nostrils, mane bristles, a black tail switch, hooves and a fine hair bump.
- **Walk (`src/gait.js`)** – lateral-sequence walk (hind leg leads the ipsilateral foreleg by ~17 % of the stride, giving the giraffe's near-pace look). Feet are planted in world space; swing feet fly to a predicted landing point. The hind leg is solved as a pantograph (femur and cannon coupled, like the reciprocal apparatus), the foreleg with a scapula that rotates with protraction and a carpus that folds as far as the reach allows; hooves roll over the toe at break-over and flip during swing. Body bob, roll and sway, a neck that swings twice per stride with a head that stabilises against it, look-around behaviour, tail swish with occasional fly swats, ear flicks, blinks, and dust puffs where hooves land.
- **World (`src/world.js`)** – sky dome reused as image-based lighting, sun with a shadow frustum that follows the animal, procedural ground, ~40k wind-animated grass tufts that wrap around the animal, distant acacias.

`vendor/three.min.js` is three.js r187 (MIT, see `vendor/THREE-LICENSE.txt`) plus `OrbitControls`, bundled once as a classic script so the page works from `file://` (ES modules are blocked there).
