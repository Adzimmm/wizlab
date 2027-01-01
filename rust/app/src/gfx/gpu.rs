//! Turns a list of shapes and panes of glass into a picture.

use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use wgpu::*;
use winit::window::Window;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Inst {
    pub r: [f32; 4],
    pub c: [f32; 4],
    pub p: [f32; 4],
    pub u: [f32; 4],
    pub k: [f32; 4],
    pub e: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct View {
    res: [f32; 2],
    zoom: f32,
    dpr: f32,
    alpha: f32,
    pad: [f32; 3],
}

pub const MELT: usize = 8;
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Pane {
    pub quad: [f32; 4],
    pub res: [f32; 2],
    pub n: f32,
    pub dpr: f32,
    pub a: f32,
    pub k: f32,
    pub bz: f32,
    pub dp: f32,
    pub ca: f32,
    pub mg: f32,
    pub hi: f32,
    pub ed: f32,
    pub sat: f32,
    pub pad: [f32; 3],
    pub sh: [f32; 4],
    pub pt: [f32; 4],
    pub r: [[f32; 4]; MELT],
    pub t: [[f32; 4]; MELT],
    pub x: [[f32; 4]; MELT],
}

pub enum Op {
    Shapes { range: Range<u32>, alpha: f32, zoom: f32 },
    /// one shape that shows a photo instead of letters
    Photo { at: u32, id: u32, alpha: f32, zoom: f32 },
    Glass(Box<Pane>),
}

/// One layer. Glass in it bends whatever the layers below have drawn.
#[derive(Default)]
pub struct Stage {
    pub ops: Vec<Op>,
}

pub struct Upload {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

/// A photo for the graphics chip: RGBA, straight alpha. The same id again replaces it.
pub struct Photo {
    pub id: u32,
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

pub struct Picture<'a> {
    pub size: [f32; 2],
    pub dpr: f32,
    pub bg: [f32; 3],
    pub inst: &'a [Inst],
    pub stages: &'a [Stage],
    pub uploads: Vec<Upload>,
    pub photos: Vec<Photo>,
    /// photos nobody will draw again
    pub gone: Vec<u32>,
}

pub const ATLAS: u32 = 2048;
/// The order in which screens of this system take their colours.
const FORMAT: TextureFormat = if cfg!(target_os = "android") { TextureFormat::Rgba8Unorm } else { TextureFormat::Bgra8Unorm };

struct Target {
    #[allow(dead_code)]
    tex: Texture,
    view: TextureView,
    /// for reading it through the one-texture layout
    bind: BindGroup,
}

/// What became of a picture.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shown {
    Yes,
    /// the window was not ready; try again
    Again,
    /// nobody can see the window
    Hidden,
}

pub struct Gpu {
    device: Device,
    queue: Queue,
    surface: Option<Surface<'static>>,
    config: SurfaceConfiguration,
    shapes: RenderPipeline,
    copy: RenderPipeline,
    down: RenderPipeline,
    up: RenderPipeline,
    glass: RenderPipeline,
    bgl_u: BindGroupLayout,
    bgl_1: BindGroupLayout,
    bgl_3: BindGroupLayout,
    smp: Sampler,
    atlas: Texture,
    atlas_bind: BindGroup,
    inst: (Buffer, u64),
    views: (Buffer, u64, BindGroup),
    panes: (Buffer, u64, BindGroup),
    size: (u32, u32),
    rt: Vec<Target>,
    glass_in: Vec<BindGroup>,
    chain: Vec<Target>, // five halvings, then light, heavy-half, heavy
    photos: HashMap<u32, (Texture, BindGroup, u32, u32)>,
    lost: Arc<AtomicBool>,
    #[allow(dead_code)]
    pub name: String,
}

const VIEW_STEP: u64 = 256;
const PANE_STEP: u64 = 512;

fn ubuf(device: &Device, layout: &BindGroupLayout, bytes: u64, each: u64) -> (Buffer, u64, BindGroup) {
    let b = device.create_buffer(&BufferDescriptor { label: None, size: bytes, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
    let g = device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout,
        entries: &[BindGroupEntry { binding: 0, resource: BindingResource::Buffer(BufferBinding { buffer: &b, offset: 0, size: std::num::NonZeroU64::new(each) }) }],
    });
    (b, bytes, g)
}

impl Gpu {
    /// `window` draws on screen; without one the picture can only be read back.
    pub async fn new(window: Option<Arc<Window>>, w: u32, h: u32) -> Result<Gpu, String> {
        let ways: &[Backends] = if cfg!(target_os = "macos") { &[Backends::METAL] } else if cfg!(windows) { &[Backends::DX12, Backends::VULKAN] } else if cfg!(target_os = "android") { &[Backends::VULKAN, Backends::GL] } else { &[Backends::VULKAN] };
        let mut all = vec![];
        for &way in ways {
            match Gpu::through(way, window.clone(), w, h).await {
                Ok(g) => return Ok(g),
                Err(e) => all.push(e),
            }
        }
        Err(all.join("; "))
    }

    async fn through(way: Backends, window: Option<Arc<Window>>, w: u32, h: u32) -> Result<Gpu, String> {
        let mut desc = InstanceDescriptor::new_without_display_handle();
        desc.backends = way;
        desc.backend_options.dx12.shader_compiler = Dx12Compiler::Fxc; // every Windows has this one
        let desc = desc.with_env();
        let inst = Instance::new(desc);
        let surface = match window {
            Some(w) => Some(inst.create_surface(w).map_err(|e| format!("no drawing surface: {e}"))?),
            None => None,
        };
        let adapter = inst
            .request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, compatible_surface: surface.as_ref(), ..Default::default() })
            .await
            .map_err(|e| format!("no graphics chip WizLab can use: {e}"))?;
        // older phones only have OpenGL ES 3.0, which cannot do everything that is asked of the others; WizLab does not need it
        let least = if way == Backends::GL { Limits::downlevel_webgl2_defaults() } else { Limits::downlevel_defaults() };
        let limits = least.using_resolution(adapter.limits());
        let (device, queue) = adapter
            .request_device(&DeviceDescriptor { label: Some("wizlab"), required_limits: limits, memory_hints: MemoryHints::MemoryUsage, ..Default::default() })
            .await
            .map_err(|e| format!("the graphics chip refused to start: {e}"))?;
        let name = adapter.get_info().name;
        // a driver that was updated or fell over: everything has to be made anew
        let lost = Arc::new(AtomicBool::new(false));
        let l = lost.clone();
        device.set_device_lost_callback(move |why, _| {
            if why != DeviceLostReason::Destroyed {
                l.store(true, Relaxed);
            }
        });
        device.on_uncaptured_error(Arc::new(|e| eprintln!("graphics: {e}")));

        let layout = |entries: &[BindGroupLayoutEntry]| device.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries });
        let tex = |binding| BindGroupLayoutEntry { binding, visibility: ShaderStages::FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: true }, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None };
        let sam = |binding| BindGroupLayoutEntry { binding, visibility: ShaderStages::FRAGMENT, ty: BindingType::Sampler(SamplerBindingType::Filtering), count: None };
        let bgl_u = layout(&[BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::VERTEX_FRAGMENT, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: None }, count: None }]);
        let bgl_1 = layout(&[tex(0), sam(1)]);
        let bgl_3 = layout(&[tex(0), tex(1), tex(2), sam(3)]);

        let (bad, broken) = (device.push_error_scope(ErrorFilter::Validation), device.push_error_scope(ErrorFilter::Internal));
        let module = |src: &'static str| device.create_shader_module(ShaderModuleDescriptor { label: None, source: ShaderSource::Wgsl(src.into()) });
        let (m_shape, m_blur, m_glass) = (module(include_str!("shapes.wgsl")), module(include_str!("blur.wgsl")), module(include_str!("glass.wgsl")));
        let over = BlendState { color: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::OneMinusSrcAlpha, operation: BlendOperation::Add }, alpha: BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::OneMinusSrcAlpha, operation: BlendOperation::Add } };
        let attrs = vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x2];
        let pipe = |groups: &[Option<&BindGroupLayout>], m: &ShaderModule, fs: &str, strip: bool, inst: bool, blend: Option<BlendState>| {
            let pl = device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 });
            let rows = [Some(VertexBufferLayout { array_stride: size_of::<Inst>() as u64, step_mode: VertexStepMode::Instance, attributes: &attrs })];
            device.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(fs),
                layout: Some(&pl),
                vertex: VertexState {
                    module: m,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: if inst { &rows } else { &[] },
                },
                primitive: PrimitiveState { topology: if strip { PrimitiveTopology::TriangleStrip } else { PrimitiveTopology::TriangleList }, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState { module: m, entry_point: Some(fs), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: FORMAT, blend, write_mask: ColorWrites::ALL })] }),
                multiview_mask: None,
                cache: None,
            })
        };
        let shapes = pipe(&[Some(&bgl_u), Some(&bgl_1)], &m_shape, "fs", true, true, Some(over));
        let copy = pipe(&[Some(&bgl_1)], &m_blur, "copy", false, false, None);
        let down = pipe(&[Some(&bgl_1)], &m_blur, "down", false, false, None);
        let up = pipe(&[Some(&bgl_1)], &m_blur, "up", false, false, None);
        let glass = pipe(&[Some(&bgl_u), Some(&bgl_3)], &m_glass, "fs", true, false, Some(over));
        let (broken, bad) = (broken.pop().await, bad.pop().await);
        if let Some(e) = broken.or(bad) {
            return Err(format!("the graphics chip refused how WizLab draws: {e}"));
        }

        let smp = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() });
        let atlas = device.create_texture(&TextureDescriptor {
            label: Some("letters"),
            size: Extent3d { width: ATLAS, height: ATLAS, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::R8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let atlas_bind = bind_1(&device, &bgl_1, &atlas.create_view(&Default::default()), &smp);
        let inst_bytes = 6000 * size_of::<Inst>() as u64;
        let inst = (vbuf(&device, inst_bytes), inst_bytes);
        let views = ubuf(&device, &bgl_u, VIEW_STEP * 16, size_of::<View>() as u64);
        let panes = ubuf(&device, &bgl_u, PANE_STEP * 64, size_of::<Pane>() as u64);

        let mut config = SurfaceConfiguration {
            usage: TextureUsages::RENDER_ATTACHMENT,
            format: FORMAT,
            color_space: SurfaceColorSpace::Srgb,
            width: w.max(1),
            height: h.max(1),
            present_mode: PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: CompositeAlphaMode::Auto,
            view_formats: vec![],
        };
        if let Some(s) = &surface {
            let caps = s.get_capabilities(&adapter);
            if !caps.formats.contains(&FORMAT) {
                return Err("this screen does not take the usual colour format".into());
            }
            if caps.alpha_modes.contains(&CompositeAlphaMode::Opaque) {
                config.alpha_mode = CompositeAlphaMode::Opaque;
            }
        }
        let mut gpu = Gpu {
            photos: HashMap::new(),
            device, queue, surface, config, shapes, copy, down, up, glass, bgl_u, bgl_1, bgl_3, smp, atlas, atlas_bind, inst, views, panes,
            size: (0, 0), rt: vec![], glass_in: vec![], chain: vec![], lost, name,
        };
        gpu.resize(w, h);
        Ok(gpu)
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) == self.size {
            return;
        }
        self.size = (w, h);
        (self.config.width, self.config.height) = (w, h);
        if let Some(s) = &self.surface {
            s.configure(&self.device, &self.config);
        }
        self.rt.clear();
        self.glass_in.clear();
        let at = |k: u32| self.target((w >> k).max(1), (h >> k).max(1));
        self.chain = [1, 2, 3, 4, 5, 1, 4, 3].map(at).into();
    }

    fn target(&self, w: u32, h: u32) -> Target {
        let tex = self.device.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());
        let bind = bind_1(&self.device, &self.bgl_1, &view, &self.smp);
        Target { tex, view, bind }
    }

    /// The graphics chip went away, and this is of no more use.
    pub fn lost(&self) -> bool {
        self.lost.load(Relaxed)
    }

    /// While the window is being pulled larger, the picture has to change together with its edge.
    #[cfg(target_os = "macos")]
    pub fn in_step(&self, on: bool) {
        if let Some(s) = self.surface.as_ref().and_then(|s| unsafe { s.as_hal::<hal::api::Metal>() }) {
            s.render_layer().lock().setPresentsWithTransaction(on);
        }
    }
    #[cfg(not(target_os = "macos"))]
    pub fn in_step(&self, _on: bool) {}

    /// Draws to the window.
    pub fn show(&mut self, pic: &Picture) -> Shown {
        // letters and photos come only once, so they are taken even when the picture is not shown
        self.take_letters(pic);
        let Some(surface) = &self.surface else { return Shown::Hidden };
        let frame = match surface.get_current_texture() {
            CurrentSurfaceTexture::Success(f) => f,
            CurrentSurfaceTexture::Suboptimal(f) => f,
            CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost => {
                surface.configure(&self.device, &self.config);
                return Shown::Again;
            }
            CurrentSurfaceTexture::Occluded => return Shown::Hidden,
            _ => return Shown::Again,
        };
        let view = frame.texture.create_view(&Default::default());
        self.paint(pic, &view);
        self.queue.present(frame);
        Shown::Yes
    }

    fn take_letters(&mut self, pic: &Picture) {
        for id in &pic.gone {
            self.photos.remove(id);
        }
        for p in &pic.photos {
            let size = Extent3d { width: p.w, height: p.h, depth_or_array_layers: 1 };
            if self.photos.get(&p.id).is_none_or(|t| (t.2, t.3) != (p.w, p.h)) {
                let tex = self.device.create_texture(&TextureDescriptor {
                    label: Some("photo"),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rgba8Unorm,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let bind = bind_1(&self.device, &self.bgl_1, &tex.create_view(&Default::default()), &self.smp);
                self.photos.insert(p.id, (tex, bind, p.w, p.h));
            }
            let place = TexelCopyTextureInfo { texture: &self.photos[&p.id].0, mip_level: 0, origin: Origin3d::ZERO, aspect: TextureAspect::All };
            self.queue.write_texture(place, &p.px, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(p.w * 4), rows_per_image: None }, size);
        }
        for u in &pic.uploads {
            self.queue.write_texture(
                TexelCopyTextureInfo { texture: &self.atlas, mip_level: 0, origin: Origin3d { x: u.x, y: u.y, z: 0 }, aspect: TextureAspect::All },
                &u.px,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(u.w), rows_per_image: None },
                Extent3d { width: u.w, height: u.h, depth_or_array_layers: 1 },
            );
        }
    }

    fn paint(&mut self, pic: &Picture, out: &TextureView) {
        let bytes: &[u8] = bytemuck::cast_slice(pic.inst);
        if bytes.len() as u64 > self.inst.1 {
            let n = (bytes.len() as u64 * 3 / 2).next_multiple_of(256);
            self.inst = (vbuf(&self.device, n), n);
        }
        self.queue.write_buffer(&self.inst.0, 0, bytes);
        let (mut vs, mut ps): (Vec<u8>, Vec<u8>) = (vec![], vec![]);
        for op in pic.stages.iter().flat_map(|s| &s.ops) {
            match op {
                Op::Shapes { alpha, zoom, .. } | Op::Photo { alpha, zoom, .. } => {
                    vs.extend(bytemuck::bytes_of(&View { res: pic.size, zoom: *zoom, dpr: pic.dpr, alpha: *alpha, pad: [0.0; 3] }));
                    vs.resize(vs.len().next_multiple_of(VIEW_STEP as usize), 0);
                }
                Op::Glass(p) => {
                    ps.extend(bytemuck::bytes_of(&**p));
                    ps.resize(ps.len().next_multiple_of(PANE_STEP as usize), 0);
                }
            }
        }
        if vs.len() as u64 > self.views.1 {
            self.views = ubuf(&self.device, &self.bgl_u, vs.len() as u64 * 2, size_of::<View>() as u64);
        }
        if ps.len() as u64 > self.panes.1 {
            self.panes = ubuf(&self.device, &self.bgl_u, ps.len() as u64 * 2, size_of::<Pane>() as u64);
        }
        self.queue.write_buffer(&self.views.0, 0, &vs);
        self.queue.write_buffer(&self.panes.0, 0, &ps);

        let last = pic.stages.len() - 1;
        while self.rt.len() < last {
            let t = self.target(self.size.0, self.size.1);
            self.glass_in.push(self.device.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &self.bgl_3,
                entries: &[
                    BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&t.view) },
                    BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&self.chain[5].view) },
                    BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&self.chain[7].view) },
                    BindGroupEntry { binding: 3, resource: BindingResource::Sampler(&self.smp) },
                ],
            }));
            self.rt.push(t);
        }

        let mut enc = self.device.create_command_encoder(&Default::default());
        let (mut vi, mut pi) = (0u32, 0u32);
        for (i, stage) in pic.stages.iter().enumerate() {
            if i > 0 && stage.ops.iter().any(|o| matches!(o, Op::Glass(p) if p.x.iter().take(p.n as usize).any(|x| x[1] > 0.0))) {
                self.blur(&mut enc, i - 1);
            }
            let dst = if i == last { out } else { &self.rt[i].view };
            let bg = Color { r: pic.bg[0] as f64, g: pic.bg[1] as f64, b: pic.bg[2] as f64, a: 1.0 };
            let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment { view: dst, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(bg), store: StoreOp::Store } })],
                ..Default::default()
            });
            if i > 0 {
                p.set_pipeline(&self.copy);
                p.set_bind_group(0, &self.rt[i - 1].bind, &[]);
                p.draw(0..3, 0..1);
            }
            for op in &stage.ops {
                match op {
                    Op::Shapes { range, .. } => {
                        if !range.is_empty() {
                            p.set_pipeline(&self.shapes);
                            p.set_bind_group(0, &self.views.2, &[vi * VIEW_STEP as u32]);
                            p.set_bind_group(1, &self.atlas_bind, &[]);
                            p.set_vertex_buffer(0, self.inst.0.slice(..));
                            p.draw(0..4, range.clone());
                        }
                        vi += 1;
                    }
                    Op::Photo { at, id, .. } => {
                        if let Some(t) = self.photos.get(id) {
                            p.set_pipeline(&self.shapes);
                            p.set_bind_group(0, &self.views.2, &[vi * VIEW_STEP as u32]);
                            p.set_bind_group(1, &t.1, &[]);
                            p.set_vertex_buffer(0, self.inst.0.slice(..));
                            p.draw(0..4, *at..*at + 1);
                        }
                        vi += 1;
                    }
                    Op::Glass(_) => {
                        if i > 0 {
                            p.set_pipeline(&self.glass);
                            p.set_bind_group(0, &self.panes.2, &[pi * PANE_STEP as u32]);
                            p.set_bind_group(1, &self.glass_in[i - 1], &[]);
                            p.draw(0..4, 0..1);
                        }
                        pi += 1;
                    }
                }
            }
        }
        self.queue.submit([enc.finish()]);
    }

    fn blur(&self, enc: &mut CommandEncoder, from: usize) {
        let src = &self.rt[from];
        let c = &self.chain;
        let steps: [(&RenderPipeline, &Target, &Target); 8] = [
            (&self.down, src, &c[0]), (&self.down, &c[0], &c[1]), (&self.down, &c[1], &c[2]), (&self.down, &c[2], &c[3]), (&self.down, &c[3], &c[4]),
            (&self.up, &c[1], &c[5]), (&self.up, &c[4], &c[6]), (&self.up, &c[6], &c[7]),
        ];
        for (pipe, a, b) in steps {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment { view: &b.view, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::BLACK), store: StoreOp::Store } })],
                ..Default::default()
            });
            p.set_pipeline(pipe);
            p.set_bind_group(0, &a.bind, &[]);
            p.draw(0..3, 0..1);
        }
    }

    /// Draws and reads the picture back as rows of RGBA.
    #[cfg(feature = "drive")]
    pub fn read(&mut self, pic: &Picture) -> (u32, u32, Vec<u8>) {
        let (w, h) = self.size;
        let t = self.target(w, h);
        self.take_letters(pic);
        self.paint(pic, &t.view);
        let row = (w * 4).next_multiple_of(256);
        let buf = self.device.create_buffer(&BufferDescriptor { label: None, size: (row * h) as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            t.tex.as_image_copy(),
            TexelCopyBufferInfo { buffer: &buf, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
            Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        buf.slice(..).map_async(MapMode::Read, |_| {});
        let _ = self.device.poll(PollType::wait_indefinitely());
        let data = buf.slice(..).get_mapped_range().expect("the picture to read");
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for p in data[(y * row) as usize..][..(w * 4) as usize].chunks_exact(4) {
                px.extend([p[2], p[1], p[0], 255]);
            }
        }
        (w, h, px)
    }
}

fn vbuf(device: &Device, bytes: u64) -> Buffer {
    device.create_buffer(&BufferDescriptor { label: None, size: bytes, usage: BufferUsages::VERTEX | BufferUsages::COPY_DST, mapped_at_creation: false })
}

fn bind_1(device: &Device, layout: &BindGroupLayout, view: &TextureView, smp: &Sampler) -> BindGroup {
    device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout,
        entries: &[BindGroupEntry { binding: 0, resource: BindingResource::TextureView(view) }, BindGroupEntry { binding: 1, resource: BindingResource::Sampler(smp) }],
    })
}
