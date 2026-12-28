// Staub und Erdkrümel (siehe `dust.rs`). Bewusst winzig: Unter Windows kostet jeder Shader
// Ladezeit. Das Licht steckt schon in der Farbe der Ecken.

import bevy_pbr::render::forward_io::VertexOutput;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let place = in.uv * 2.0 - 1.0;
    // Kleine Werte ergeben eine weiche Wolke, große einen festen Krümel mit glattem Rand.
    // Der Zusatz macht aus dem Kreis einen Brocken mit einer dicken und einer spitzen Seite.
    let shape = dot(place, place) + 0.55 * place.x * (place.x * place.x - 1.6 * place.y * place.y);
    let alpha = saturate(in.color.a * (1.0 - shape) - 0.1);
    return vec4<f32>(in.color.rgb * (1.0 + 0.4 * place.y), alpha);
}
