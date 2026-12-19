// Per-frame parameters, shared layout (std140, vec4 only) between C++ and GLSL.
P(vec4, res)       // width, height, time [s], pixel angle [rad]
P(vec4, camPos)    // xyz [km], tan(fov/2)
P(vec4, camFwd)    // xyz, tileOffsetY
P(vec4, camRight)  // xyz, quality (1 = full)
P(vec4, camUp)     // xyz, unused
P(vec4, sunDir)    // xyz, sun intensity
P(vec4, ev)        // chargeStart, converge, fire, impact [s, absolute]
P(vec4, ev2)       // breakup [s abs], fireball radius [planet radii], shock radius [pr], fireball intensity
P(vec4, ev3)       // atmosphere alpha, crack progress, magma heat, beam fade
P(vec4, misc)      // nShips, nFrag, maxSteps, noTraffic (1 = skip trench traffic, used for camera clearance)
P(vec4, jit)       // sample offset in [0,1)^2 (R2 sequence), sample index, samples per frame
A(vec4, shipPos, 16)  // centre xyz [km], length [km]
A(vec4, shipDir, 16)  // forward xyz, class
A(vec4, shipUp, 16)   // up xyz (banked), engine throttle
A(vec4, frag, 64)     // seed direction xyz, radial displacement [planet radii]
A(vec4, fragRot, 64)  // tumble axis xyz, tumble angle [rad]
A(vec4, fragOff, 64)  // lateral offset xyz [planet radii], core radius of the fragment body
A(vec4, fragB, 64)    // bounding sphere centre xyz [planet radii, planet-centred], radius
A(vec4, fragNb, 64)   // 12 neighbour indices, 3 per component packed as 6-bit fields
