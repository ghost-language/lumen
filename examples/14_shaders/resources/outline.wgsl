struct Numbers { color: vec4f }

// A clear pixel beside one that is not is part of the outline.
fn paint(pixel: Pixel) -> vec4f {
    let step = 1.0 / texture_size();
    let own = texel(pixel.uv);
    let beside = max(
        max(texel(pixel.uv + vec2f(step.x, 0.0)).a, texel(pixel.uv - vec2f(step.x, 0.0)).a),
        max(texel(pixel.uv + vec2f(0.0, step.y)).a, texel(pixel.uv - vec2f(0.0, step.y)).a),
    );
    return mix(numbers.color * beside, own * pixel.color, own.a);
}
