// One instanced shader draws every box, letter, fade, arc and line.
struct View { res: vec2f, zoom: f32, dpr: f32, alpha: f32, a: f32, b: vec2f };
@group(0) @binding(0) var<uniform> v: View;
@group(1) @binding(0) var atlas: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;

struct In {
  @location(0) r: vec4f,   // x y w h
  @location(1) c: vec4f,   // colour
  @location(2) p: vec4f,   // radius, stroke, softness, kind
  @location(3) u: vec4f,   // place in the atlas, or numbers for fades, arcs and lines
  @location(4) k: vec4f,   // clip box: left top right bottom
  @location(5) e: vec2f,   // how far the clip box fades at its bottom and top
};
struct Out {
  @builtin(position) pos: vec4f,
  @location(0) l: vec2f,
  @location(1) t: vec2f,
  @location(2) q: vec2f,
  @location(3) @interpolate(flat) r: vec4f,
  @location(4) @interpolate(flat) c: vec4f,
  @location(5) @interpolate(flat) p: vec4f,
  @location(6) @interpolate(flat) u: vec4f,
  @location(7) @interpolate(flat) k: vec4f,
  @location(8) @interpolate(flat) e: vec2f,
};

@vertex fn vs(a: In, @builtin(vertex_index) i: u32) -> Out {
  let q = vec2f(f32(i & 1u), f32(i >> 1u));
  let pad = select(0., 1. + a.p.z, a.p.w < .5 || a.p.w > 2.5);
  let p = a.r.xy - pad + q * (a.r.zw + 2. * pad);
  var o: Out;
  o.l = p - a.r.xy - a.r.zw * .5;
  o.t = a.u.xy + q * a.u.zw;
  o.q = p;
  o.r = a.r; o.c = a.c; o.p = a.p; o.u = a.u; o.k = a.k; o.e = a.e;
  let c = v.res * .5;
  o.pos = vec4f(((p - c) * v.zoom + c) / v.res * vec2f(2., -2.) + vec2f(-1., 1.), 0., 1.);
  return o;
}

@fragment fn fs(i: Out) -> @location(0) vec4f {
  let h = i.r.zw * .5;
  var a = 0.; var rgb = i.c.rgb;
  if (i.p.w > 5.5) {                   // rounded box that runs from one colour to another
    let r = min(i.p.x, min(h.x, h.y));
    let b = abs(i.l) - h + r;
    a = clamp(.5 - (length(max(b, vec2f(0.))) + min(max(b.x, b.y), 0.) - r) * v.dpr, 0., 1.);
    rgb = mix(i.c.rgb, i.u.rgb, clamp(select((i.l.x / i.r.z + i.l.y / i.r.w) * .5, i.l.x / i.r.z, i.u.w > .5) + .5, 0., 1.));
  } else if (i.p.w < .5) {             // rounded box, stroke or soft shadow
    let r = min(i.p.x, min(h.x, h.y));
    let q = abs(i.l) - h + r;
    var d = length(max(q, vec2f(0.))) + min(max(q.x, q.y), 0.) - r;
    if (i.p.y > 0.) { d = abs(d + i.p.y * .5) - i.p.y * .5; }
    if (i.p.z > 0.) { a = 1. - smoothstep(-i.p.z, i.p.z, d); } else { a = clamp(.5 - d * v.dpr, 0., 1.); }
  } else if (i.p.w < 1.5) {            // letters and icons
    a = textureSampleLevel(atlas, smp, i.t, 0.).r;
  } else if (i.p.w < 2.5) {            // fade from u.x to u.y
    let t = select(i.l.y / i.r.w, i.l.x / i.r.z, i.u.z < .5) + .5;
    a = mix(i.u.x, i.u.y, smoothstep(0., 1., t));
  } else if (i.p.w < 3.5) {            // arc, clockwise from the top
    let w = i.p.y; let R = h.x - w * .5; let m = (i.u.x + i.u.y) * .5; let s = (i.u.y - i.u.x) * .5;
    let y = atan2(i.l.x, -i.l.y) - m + 3.14159265;
    let g = y - floor(y / 6.2831853) * 6.2831853 - 3.14159265;
    var d = abs(length(i.l) - R) - w * .5;
    if (abs(g) > s) {
      d = min(length(i.l - R * vec2f(sin(i.u.x), -cos(i.u.x))), length(i.l - R * vec2f(sin(i.u.y), -cos(i.u.y)))) - w * .5;
    }
    a = clamp(.5 - d * v.dpr, 0., 1.);
  } else if (i.p.w > 4.5) {            // photo with round corners
    let r = min(i.p.x, min(h.x, h.y));
    let b = abs(i.l) - h + r;
    a = clamp(.5 - (length(max(b, vec2f(0.))) + min(max(b.x, b.y), 0.) - r) * v.dpr, 0., 1.);
    let q = clamp(i.l / i.r.zw + .5, vec2f(0.), vec2f(1.));
    let t = textureSampleLevel(atlas, smp, i.u.xy + q * i.u.zw, 0.);
    rgb = t.rgb; a *= t.a;
  } else {                             // line with round ends, between u.xy and u.zw
    let p = i.q - i.u.xy; let b = i.u.zw - i.u.xy;
    let d = length(p - b * clamp(dot(p, b) / max(dot(b, b), 1e-6), 0., 1.)) - i.p.x;
    a = clamp(.5 - d * v.dpr, 0., 1.);
  }
  let k = clamp(vec4f(i.q - i.k.xy, i.k.zw - i.q) * v.dpr + .5, vec4f(0.), vec4f(1.));
  a *= k.x * k.y * k.z * k.w;
  if (i.e.x > 0.) { a *= smoothstep(0., i.e.x, i.k.w - i.q.y); }
  if (i.e.y > 0.) { a *= smoothstep(0., i.e.y, i.q.y - i.k.y); }
  a *= i.c.a * v.alpha;
  // wide glows change so slowly that their steps would show as rings; a grain finer than one step hides them
  var grain = 0.;
  if (i.p.w < .5 && i.p.z > 60. && a > 0.) { grain = (fract(52.9829189 * fract(dot(floor(i.q * v.dpr), vec2f(.06711056, .00583715)))) - .5) / 255.; }
  return vec4f(rgb * a + grain, a);
}
