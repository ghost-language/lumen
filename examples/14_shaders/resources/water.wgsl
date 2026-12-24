struct Numbers { size: vec2f }

// Three waves that go different ways, and light where they meet.
fn paint(pixel: Pixel) -> vec4f {
    let at = pixel.position.xy / numbers.size.y * 12.0;
    let t = time();
    var height = sin(at.x + t) + sin(at.y * 1.3 - t * 0.7) + sin((at.x + at.y) * 0.7 + t * 1.3);
    height = height / 6.0 + 0.5;
    let foam = smoothstep(0.86, 0.9, height);
    let color = mix(vec3f(0.04, 0.16, 0.3), vec3f(0.12, 0.45, 0.6), height);
    return vec4f(mix(color, vec3f(0.8, 0.95, 1.0), foam), 1.0);
}
