// Liquid Glass: shapes melt together, then light bends through a rounded rim.
struct G {
  quad: vec4f,
  res: vec2f, n: f32, dpr: f32,
  a: f32, k: f32, bz: f32, dp: f32,      // opacity, how far shapes reach for each other, rim width, depth
  ca: f32, mg: f32, hi: f32, ed: f32,    // colour split, magnify, highlight, edge shade
  sat: f32, z0: f32, z1: f32, z2: f32,
  sh: vec4f,                             // shadow: strength, drop, spread
  pt: vec4f,                             // pointer: x, y, glow
  r: array<vec4f, 8>,                    // x y w h
  t: array<vec4f, 8>,                    // tint
  x: array<vec4f, 8>,                    // radius, frost
};
@group(0) @binding(0) var<uniform> g: G;
@group(1) @binding(0) var sharp: texture_2d<f32>;
@group(1) @binding(1) var light: texture_2d<f32>;
@group(1) @binding(2) var heavy: texture_2d<f32>;
@group(1) @binding(3) var s: sampler;

struct Out { @builtin(position) pos: vec4f, @location(0) p: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
  let p = g.quad.xy + vec2f(f32(i & 1u), f32(i >> 1u)) * g.quad.zw;
  return Out(vec4f(p / g.res * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.), p);
}

// capsules stay round; panels get a softer corner than a plain circle
fn shape(p: vec2f, i: i32) -> f32 {
  let r = g.r[i]; let h = r.zw * .5; let m = min(h.x, h.y);
  var a = min(g.x[i].x, m);
  let k = clamp((m - a) / max(a, 1.), 0., 1.); let n = mix(2., 2.7, k);
  a = min(m, a * (1. + .22 * k));
  let q = abs(p - r.xy - h) - h + a; let c = max(q, vec2f(0.));
  var len = max(c.x, c.y);
  if (c.x > 0. && c.y > 0.) { if (n < 2.01) { len = length(c); } else { len = pow(pow(c.x, n) + pow(c.y, n), 1. / n); } }
  return min(max(q.x, q.y), 0.) + len - a;
}
fn field(p: vec2f) -> f32 {
  var d = 1e4;
  for (var i = 0; i < i32(g.n); i++) { let b = shape(p, i); let h = max(g.k - abs(d - b), 0.) / g.k; d = min(d, b) - h * h * g.k * .25; }
  return d;
}
fn look(q: vec2f, f: f32) -> vec3f {
  let uv = q / g.res; let l = textureSampleLevel(light, s, uv, 0.).rgb;
  if (f < .5) { return mix(textureSampleLevel(sharp, s, uv, 0.).rgb, l, f * 2.); }
  return mix(l, textureSampleLevel(heavy, s, uv, 0.).rgb, f * 2. - 1.);
}

@fragment fn fs(i: Out) -> @location(0) vec4f {
  let p = i.p;
  var d = 1e4; var frost = g.x[0].y; var tint = g.t[0];
  for (var j = 0; j < i32(g.n); j++) {
    let b = shape(p, j); let h = max(g.k - abs(d - b), 0.) / g.k;
    var w = select(h * .5, 1. - h * .5, b < d); if (j == 0) { w = 1.; }
    frost = mix(frost, g.x[j].y, w); tint = mix(tint, g.t[j], w); d = min(d, b) - h * h * g.k * .25;
  }
  if (d > g.sh.y + g.sh.z) { return vec4f(0.); }
  let aa = clamp(.5 - d * g.dpr, 0., 1.);
  var sh = 0.;
  if (aa < 1.) { sh = g.sh.x * pow(clamp(1. - field(p - vec2f(0., g.sh.y)) / g.sh.z, 0., 1.), 2.4); }
  if (aa < .004) { return vec4f(0., 0., 0., sh * g.a); }

  let at = mix(p, g.r[0].xy + g.r[0].zw * .5, g.mg);
  var n = vec2f(0.);
  let depth = max(-d, 0.); let u = 1. - clamp(depth / g.bz, 0., 1.); let rim = u * u; let f = frost * mix(1., .28, rim);
  var c: vec3f;
  if (u > 0.) {                          // the rim: a rounded edge that bends light inward
    let e = vec2f(.7, 0.);
    n = vec2f(field(p + e.xy) - field(p - e.xy), field(p + e.yx) - field(p - e.yx)); n /= max(length(n), 1e-4);
    let rise = sqrt(sqrt(max(1. - rim * rim, 1e-3))); let slope = u * rim / (rise * rise * rise);
    let r = refract(vec3f(0., 0., -1.), normalize(vec3f(n * slope * g.dp / g.bz, 1.)), .667);
    let off = r.xy / max(-r.z, .15) * g.dp * (.35 + .65 * rise);
    c = vec3f(look(at + off * (1. - g.ca), f).r, look(at + off, f).g, look(at + off * (1. + g.ca), f).b);
  } else { c = look(at, f); }
  c = mix(vec3f(dot(c, vec3f(.2126, .7152, .0722))), c, g.sat + .25 * rim);
  c = mix(c, tint.rgb, tint.a * mix(1., .5, rim));
  let lit = dot(n, vec2f(-.42, -.907));  // the light stands at the upper left
  let line = 1. - smoothstep(.2, 1.7, depth); let face = pow(abs(lit), 1.6) * select(.62, 1., lit > 0.);
  c += line * (.10 + .90 * face) * g.hi + u * u * u * .10 * max(lit, 0.) * g.hi;
  c -= (u * u * u * .07 * max(-lit, 0.) + (1. - smoothstep(0., 1.4, depth)) * (1. - face)) * g.ed;
  let m = p - g.pt.xy; c += g.pt.z * exp(-dot(m, m) / 7200.) * .15 * (g.hi + .2);
  c += (fract(sin(dot(p, vec2f(12.9898, 78.233))) * 43758.5453) - .5) / 255.;
  return vec4f(clamp(c, vec3f(0.), vec3f(1.)) * aa, aa + (1. - aa) * sh) * g.a;
}
