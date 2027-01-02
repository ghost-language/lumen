// What each pixel of a picture becomes that is drawn with this shader.
fn paint(pixel: Pixel) -> vec4f {
    return texel(pixel.uv) * pixel.color;
}
