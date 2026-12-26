//! Mipmaps auf der CPU. Bevy erzeugt für JPEG und PNG keine, ohne sie flimmert der Boden.

use std::sync::OnceLock;

use bevy::image::Image;
use bevy::render::render_resource::TextureFormat;

/// Ergänzt alle Mip-Stufen eines Bildes mit 8 Bit je Kanal (RGBA), auch für Texturstapel.
/// Farbbilder (sRGB) werden linear gemittelt. Gibt `false` zurück, wenn das Bild nicht passt.
pub fn generate(image: &mut Image) -> bool {
    let srgb = match image.texture_descriptor.format {
        TextureFormat::Rgba8UnormSrgb => true,
        TextureFormat::Rgba8Unorm => false,
        _ => return false,
    };
    let (w, h) = (image.width() as usize, image.height() as usize);
    let layers = image.texture_descriptor.size.depth_or_array_layers as usize;
    if image.texture_descriptor.mip_level_count != 1 {
        return false;
    }
    let Some(data) = image
        .data
        .as_mut()
        .filter(|d| d.len() == w * h * 4 * layers)
    else {
        return false;
    };
    // Reihenfolge der Daten: Schicht für Schicht, darin alle Stufen.
    let mut out = Vec::with_capacity(data.len() * 4 / 3 + 64);
    let mut levels = 1;
    for layer in data.chunks_exact(w * h * 4) {
        levels = push_levels(&mut out, layer, w, h, srgb);
    }
    *data = out;
    image.texture_descriptor.mip_level_count = levels;
    true
}

/// Wie [`generate`] für ein Bild mit Alpha-Maske. Beim Verkleinern verlieren dünne Nadeln Alpha,
/// Bäume würden in der Ferne kahl. Deshalb wird Alpha je Stufe so verstärkt, dass gleich viele
/// Punkte über der Schwelle liegen wie im Original.
pub fn generate_masked(image: &mut Image, cutoff: f32) -> bool {
    let (mut w, mut h) = (image.width() as usize, image.height() as usize);
    if !generate(image) {
        return false;
    }
    let Some(data) = image.data.as_mut() else {
        return false;
    };
    let limit = (cutoff * 255.0) as usize;
    let (mut start, mut wanted) = (0, None);
    while start < data.len() {
        let level = &mut data[start..start + w * h * 4];
        let mut histogram = [0usize; 256];
        for texel in level.chunks_exact(4) {
            histogram[usize::from(texel[3])] += 1;
        }
        // Anteil der sichtbaren Punkte, wenn die Schwelle bei `from` läge.
        let share = |from: usize| histogram[from..].iter().sum::<usize>() as f32 / (w * h) as f32;
        match wanted {
            None => wanted = Some(share(limit)),
            Some(wanted) => {
                let reached = (1..=limit).rev().find(|a| share(*a) >= wanted);
                let gain = limit as f32 / reached.unwrap_or(limit) as f32;
                for texel in level.chunks_exact_mut(4) {
                    texel[3] = (f32::from(texel[3]) * gain).min(255.0) as u8;
                }
            }
        }
        start += w * h * 4;
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
    }
    true
}

/// Hängt eine Schicht mit allen verkleinerten Stufen an und liefert deren Anzahl.
fn push_levels(data: &mut Vec<u8>, layer: &[u8], mut w: usize, mut h: usize, srgb: bool) -> u32 {
    let mut start = data.len();
    data.extend_from_slice(layer);
    let mut levels = 1;
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let next = data.len();
        for y in 0..nh {
            let (y0, y1) = ((y * 2).min(h - 1), (y * 2 + 1).min(h - 1));
            for x in 0..nw {
                let (x0, x1) = ((x * 2).min(w - 1), (x * 2 + 1).min(w - 1));
                let at = [(y0, x0), (y0, x1), (y1, x0), (y1, x1)]
                    .map(|(py, px)| start + (py * w + px) * 4);
                for c in 0..4 {
                    let texels = at.map(|i| data[i + c]);
                    data.push(if srgb && c < 3 {
                        average_srgb(texels)
                    } else {
                        (texels
                            .iter()
                            .map(|t| u32::from(*t))
                            .sum::<u32>()
                            .div_ceil(4)) as u8
                    });
                }
            }
        }
        (start, w, h) = (next, nw, nh);
        levels += 1;
    }
    levels
}

fn average_srgb(texels: [u8; 4]) -> u8 {
    static TO_LINEAR: OnceLock<[f32; 256]> = OnceLock::new();
    static TO_SRGB: OnceLock<Vec<u8>> = OnceLock::new();
    let to_linear = TO_LINEAR.get_or_init(|| {
        std::array::from_fn(|i| {
            let c = i as f32 / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
    });
    let to_srgb = TO_SRGB.get_or_init(|| {
        (0..=4095)
            .map(|i| {
                let l = i as f32 / 4095.0;
                let c = if l <= 0.003_130_8 {
                    l * 12.92
                } else {
                    1.055 * l.powf(1.0 / 2.4) - 0.055
                };
                (c * 255.0).round() as u8
            })
            .collect()
    });
    let mean = texels
        .iter()
        .map(|t| to_linear[usize::from(*t)])
        .sum::<f32>()
        / 4.0;
    to_srgb[(mean * 4095.0).round() as usize]
}
