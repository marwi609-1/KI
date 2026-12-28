// Schlanker Oberflächen-Shader für alles in der Landschaft und am Bike (siehe `look.rs`).
//
// Er nutzt die Bindungen von Bevys `StandardMaterial`, rechnet aber nur, was das Spiel braucht:
// eine Sonne mit einer Schattenstufe, Himmelslicht aus der vorberechneten Umgebung und Nebel.
// Bevys eigener Shader enthält dazu Schleifen über Punkt-, Spot- und Flächenlichter. Unter
// Windows (Direct3D 11) kostet deren Übersetzung viele Sekunden.
//
// Voraussetzungen: HDR-Kamera (Tonemapping läuft als eigener Schritt), keine gespiegelten Modelle.
// Meshes mit Tangenten bekommen Normalen- und ARM-Textur (AO, Rauheit, Metall), andere nicht.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings as view_bindings,
    mesh_view_types::DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT,
    pbr_bindings,
    pbr_lighting as lighting,
    shadow_sampling::sample_shadow_map,
    shadows::world_to_directional_light_local,
};

const PI: f32 = 3.14159265;

// Nur der Boden (GROUND, siehe `GroundMaterial`) bindet und benutzt diese Texturen.
@group(constants::MATERIAL_BIND_GROUP) @binding(100) var ground_color: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var ground_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var ground_shape: texture_2d_array<f32>;

// Kantenlänge der Bodentexturen in der Natur, in Metern.
const GROUND_TILE: f32 = 2.0;

struct Ground {
    color: vec3<f32>,
    // Neigung der Oberfläche nach Osten und Süden.
    tilt: vec2<f32>,
}

// Mischt die zwei stärksten der vier Schichten. Hohe Stellen (Steine, Halme) setzen sich
// gegen niedrige durch, dadurch entstehen natürliche Ränder statt weicher Verläufe.
fn sample_ground(place: vec2<f32>, shares: vec4<f32>) -> Ground {
    let uv = place / GROUND_TILE;
    // Dieselbe Höhe stark vergrößert bricht die Wiederholung und die Ränder auf.
    let wide = textureSample(ground_shape, ground_sampler, uv * 0.053, 3).b;
    let broad = textureSample(ground_shape, ground_sampler, uv * 0.171 + vec2<f32>(0.37), 0).b;
    let rough_edge = (wide - 0.5) * 0.55 + (broad - 0.5) * 0.35;
    let earth = max(1.0 - shares.x - shares.y - shares.z, 0.0);
    let w = vec4<f32>(earth, shares.x + rough_edge * 0.5, shares.y - rough_edge * 0.6, shares.z + rough_edge * 0.6);

    var first = 0;
    for (var i = 1; i < 4; i++) {
        if w[i] > w[first] { first = i; }
    }
    var second = select(0, 1, first == 0);
    for (var i = 0; i < 4; i++) {
        if i != first && w[i] > w[second] { second = i; }
    }
    let shape_a = textureSample(ground_shape, ground_sampler, uv, first).rgb;
    let shape_b = textureSample(ground_shape, ground_sampler, uv, second).rgb;
    let color_a = textureSample(ground_color, ground_sampler, uv, first).rgb;
    let color_b = textureSample(ground_color, ground_sampler, uv, second).rgb;
    let lead = (w[second] + 0.45 * shape_b.b) - (w[first] + 0.45 * shape_a.b);
    let t = smoothstep(-0.14, 0.14, lead);

    var out: Ground;
    out.color = mix(color_a, color_b, t) * (0.72 + 0.56 * wide) * shares.w;
    let n = mix(shape_a.rg, shape_b.rg, t) * 2.0 - 1.0;
    out.tilt = vec2<f32>(n.x, -n.y);
    return out;
}

fn sun_shadow(world_position: vec4<f32>, normal: vec3<f32>, distance: f32, frag_coord: vec2<f32>) -> f32 {
    let light = &view_bindings::lights.directional_lights[0];
    if ((*light).flags & DIRECTIONAL_LIGHT_FLAGS_SHADOWS_ENABLED_BIT) == 0u {
        return 1.0;
    }
    let cascade = &(*light).cascades[0];
    let offset = (*light).shadow_normal_bias * (*cascade).texel_size * normal
        + (*light).shadow_depth_bias * (*light).direction_to_light.xyz;
    let local = world_to_directional_light_local(
        0u, 0u, vec4<f32>(world_position.xyz + offset, world_position.w));
    if local.w == 0.0 {
        return 1.0;
    }
    let shadow = sample_shadow_map(
        local.xy, local.z, i32((*light).depth_texture_base_index), frag_coord, (*cascade).texel_size);
    // Am Ende der Schattenreichweite weich ausblenden.
    return mix(shadow, 1.0, smoothstep(0.8, 1.0, distance / (*cascade).far_bound));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let to_eye = view_bindings::view.world_position.xyz - in.world_position.xyz;
    let distance = max(length(to_eye), 0.0001);
    var base = pbr_bindings::material.base_color;
    @if(VERTEX_COLORS && !GROUND)
    base *= in.color;
    @if(VERTEX_UVS_A)
    let uv = (pbr_bindings::material.uv_transform * vec3<f32>(in.uv, 1.0)).xy;
    @if(VERTEX_UVS_A)
    base *= textureSample(pbr_bindings::base_color_texture, pbr_bindings::base_color_sampler, uv);

    var roughness_in = pbr_bindings::material.perceptual_roughness;
    var metallic = pbr_bindings::material.metallic;
    var occlusion = 1.0;
    // Bäume und Felsen (thickness > 0, siehe `nature.rs`) haben gerundete Normalen, die auf
    // beiden Seiten einer Karte gelten.
    let translucency = pbr_bindings::material.thickness;
    let surface_normal = normalize(in.world_normal)
        * select(-1.0, 1.0, is_front || translucency > 0.0);
    var N = surface_normal;
@if(VERTEX_TANGENTS && VERTEX_UVS_A) {
    let arm = textureSample(
        pbr_bindings::metallic_roughness_texture, pbr_bindings::metallic_roughness_sampler, uv).rgb;
    occlusion = arm.r;
    roughness_in *= arm.g;
    metallic *= arm.b;
    let Nt = textureSample(
        pbr_bindings::normal_map_texture, pbr_bindings::normal_map_sampler, uv).rgb * 2.0 - 1.0;
    let B = in.world_tangent.w * cross(in.world_normal, in.world_tangent.xyz);
    N = normalize(Nt.x * in.world_tangent.xyz + Nt.y * B + Nt.z * in.world_normal);
}

@if(GROUND) {
    let ground = sample_ground(in.world_position.xz, in.color);
    base = vec4<f32>(ground.color, 1.0);
    // In der Ferne flimmern feine Normalen nur, deshalb laufen sie aus.
    let detail = 1.0 - 0.85 * smoothstep(12.0, 60.0, distance);
    N = normalize(surface_normal + vec3<f32>(ground.tilt.x, 0.0, ground.tilt.y) * detail);
}

    @if(MAY_DISCARD)
    if base.a < pbr_bindings::material.alpha_cutoff {
        discard;
    }

    let V = to_eye / distance;
    let NdotV = max(dot(N, V), 0.0001);
    let roughness = lighting::perceptualRoughnessToRoughness(roughness_in);
    let reflectance = pbr_bindings::material.reflectance;
    let F0 = mix(0.16 * reflectance * reflectance, base.rgb, metallic);
    let diffuse_color = base.rgb * (1.0 - metallic);

    // Sonne: Lambert plus GGX.
    let light = &view_bindings::lights.directional_lights[0];
    let L = (*light).direction_to_light.xyz;
    let sun_color = (*light).color.rgb;
    let H = normalize(L + V);
    let NdotL = saturate(dot(N, L));
    let specular = lighting::D_GGX(roughness, saturate(dot(N, H)))
        * lighting::V_SmithGGXCorrelated(roughness, NdotV, max(NdotL, 0.0001))
        * lighting::F_Schlick_vec(F0, 1.0, saturate(dot(L, H)));
    let shadow = sun_shadow(in.world_position, surface_normal, distance, in.position.xy);
    var light_out = (diffuse_color / PI + specular) * sun_color * NdotL * shadow;

@if(MAY_DISCARD && VERTEX_COLORS) {
    // Nadeln (Vertex-Alpha 1, Holz und Stein 0,5) scheinen im Gegenlicht durch.
    let through = translucency * saturate(in.color.a * 2.0 - 1.0);
    let glow_through = 0.4 * saturate(-dot(N, L)) + 0.45 * pow(saturate(dot(-V, L)), 8.0);
    light_out += diffuse_color * vec3<f32>(0.85, 1.0, 0.35) / PI * sun_color * shadow * through * glow_through;
}

@if(ENVIRONMENT_MAP) {
    // Himmelslicht. Bevys Würfeltexturen sind linkshändig, daher das negative Z.
    let intensity = view_bindings::light_probes.intensity_for_view;
    let irradiance = textureSampleLevel(
        view_bindings::diffuse_environment_map, view_bindings::environment_map_sampler,
        vec3<f32>(N.xy, -N.z), 0.0).rgb;
    let R = mix(N, reflect(-V, N), 1.0 - roughness * roughness);
    let level = roughness_in * f32(view_bindings::light_probes.smallest_specular_mip_level_for_view);
    let radiance = textureSampleLevel(
        view_bindings::specular_environment_map, view_bindings::environment_map_sampler,
        vec3<f32>(R.xy, -R.z), level).rgb;
    let F_ab = lighting::F_AB(roughness_in, NdotV);
    let reflected = (F0 * F_ab.x + F_ab.y) * saturate(dot(F0, vec3<f32>(16.5)));
    light_out += (diffuse_color * (1.0 - reflected) * irradiance + reflected * radiance)
        * intensity * occlusion;
}

    var color = light_out * view_bindings::view.exposure;

@if(DISTANCE_FOG) {
    // Quadratischer Nebel, zur Sonne hin wärmer.
    let glow = pow(max(dot(-V, L), 0.0), view_bindings::fog.directional_light_exponent)
        * sun_color * view_bindings::view.exposure
        * view_bindings::fog.directional_light_color.rgb * view_bindings::fog.directional_light_color.a;
    let depth = distance * view_bindings::fog.be.x;
    color = mix(view_bindings::fog.base_color.rgb + glow, color, exp(-depth * depth));
}

    var out: FragmentOutput;
    out.color = vec4<f32>(color, 1.0);
    return out;
}
