// Copies, and the two halves of a dual-filter blur.
@group(0) @binding(0) var t: texture_2d<f32>;
@group(0) @binding(1) var s: sampler;
struct Out { @builtin(position) pos: vec4f, @location(0) uv: vec2f };

@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return Out(vec4f(p.x * 2. - 1., 1. - p.y * 2., 0., 1.), p);
}
fn at(p: vec2f) -> vec3f { return textureSampleLevel(t, s, p, 0.).rgb; }

@fragment fn copy(i: Out) -> @location(0) vec4f { return vec4f(at(i.uv), 1.); }

@fragment fn down(i: Out) -> @location(0) vec4f {
  let h = .5 / vec2f(textureDimensions(t));
  let c = at(i.uv) * 4. + at(i.uv - h) + at(i.uv + h) + at(i.uv + vec2f(h.x, -h.y)) + at(i.uv - vec2f(h.x, -h.y));
  return vec4f(c / 8., 1.);
}
@fragment fn up(i: Out) -> @location(0) vec4f {
  let h = .5 / vec2f(textureDimensions(t));
  var c = at(i.uv + vec2f(-2. * h.x, 0.)) + at(i.uv + vec2f(2. * h.x, 0.)) + at(i.uv + vec2f(0., 2. * h.y)) + at(i.uv - vec2f(0., 2. * h.y));
  c += 2. * (at(i.uv + vec2f(-h.x, h.y)) + at(i.uv + h) + at(i.uv + vec2f(h.x, -h.y)) + at(i.uv - h));
  return vec4f(c / 12., 1.);
}
