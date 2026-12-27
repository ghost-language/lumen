struct Numbers { strength: f32, offset: vec2f }

fn paint(pixel: Pixel) -> vec4f {
    return texel(pixel.uv + numbers.offset * sin(time())) * pixel.color * numbers.strength;
}
