//! Paints with the GPU, through Rune. This is the only file that knows of either.
//!
//! The screen is a texture of its own, which is copied to the window once a frame
//! is finished: what is on it can be read back at any time, and a game drawn at one
//! size is not drawn again for a display that packs several pixels into one.

use super::{Blend, Filter, Frame, Painter, Rgba, ShaderId, Step, TextureId, Vertex};
use rune_gpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingResource, BindingType, BlendComponent, BlendFactor,
    BlendOperation, BlendState, Buffer, BufferBindingType, BufferDescriptor, BufferUsages,
    ColorTargetState, ColorWrites, CurrentSurfaceTexture, Device, DeviceDescriptor, Extent3d,
    FilterMode, FragmentState, IndexFormat, Instance, InstanceDescriptor, LoadOp, MapMode,
    Operations, Origin3d, PipelineLayout, PipelineLayoutDescriptor, PollType, PowerPreference,
    PresentMode, Queue, RenderPass, RenderPassColorAttachment, RenderPassDescriptor,
    RenderPipeline, RenderPipelineDescriptor, RequestAdapterOptions, Sampler, SamplerBindingType,
    SamplerDescriptor, ShaderModule, ShaderModuleDescriptor, ShaderSource, ShaderStages, StoreOp,
    Surface, SurfaceConfiguration, TexelCopyBufferInfo, TexelCopyBufferLayout,
    TexelCopyTextureInfo, Texture, TextureAspect, TextureDescriptor, TextureDimension,
    TextureFormat, TextureSampleType, TextureUsages, TextureView, TextureViewDimension,
    VertexAttribute, VertexBufferLayout, VertexFormat, VertexState, VertexStepMode,
};
use rune_window::window::Window;
use std::collections::HashMap;
use std::sync::Arc;

/// What Lumen's own drawing needs of a shader. A game's is put in front of it.
const DRAWING: &str = r#"
@fragment
fn lumen_plain(in: Pixel) -> @location(0) vec4f {
    return textureSample(lumen_texture, lumen_sampler, in.uv) * in.color;
}
"#;

const PIXELS: TextureFormat = TextureFormat::Rgba8Unorm;

/// How many bytes a corner takes in the buffer.
const CORNER: usize = 20;

/// Where the numbers of one draw begin: what every GPU can do.
const SLOT: usize = 256;

/// The most bytes that a game can give one shader.
pub const MOST_NUMBERS: usize = 4096;

struct Picture {
    texture: Texture,
    view: TextureView,
    group: BindGroup,
    size: [u32; 2],
}

/// The window and how frames reach it.
struct Shown {
    window: Arc<Window>,
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    pipeline: RenderPipeline,
}

/// The painter that players see.
pub struct Gpu {
    device: Device,
    queue: Queue,
    shown: Option<Shown>,
    screen: Picture,
    /// A white pixel, which plain colour is drawn with.
    white: Picture,
    textures: HashMap<TextureId, Picture>,
    shaders: HashMap<ShaderId, ShaderModule>,
    next: u32,
    plain: ShaderModule,
    layout: PipelineLayout,
    texture_layout: BindGroupLayout,
    numbers_layout: BindGroupLayout,
    pipelines: HashMap<(Option<ShaderId>, Blend), RenderPipeline>,
    nearest: Sampler,
    linear: Sampler,
    vertices: Room,
    indices: Room,
    numbers: Room,
    numbers_group: BindGroup,
    /// Both are kept from frame to frame, so that drawing needs no new memory.
    corners: Vec<u8>,
    bytes: Vec<u8>,
    name: String,
}

/// A buffer that grows when it has to.
struct Room {
    buffer: Buffer,
    size: usize,
    usage: BufferUsages,
}

impl Room {
    fn new(device: &Device, size: usize, usage: BufferUsages) -> Room {
        let usage = usage | BufferUsages::COPY_DST;
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("lumen"),
            size: size as u64,
            usage,
            mapped_at_creation: false,
        });
        Room { buffer, size, usage }
    }

    /// Fills it, and says whether it had to be made anew.
    fn fill(&mut self, device: &Device, queue: &Queue, bytes: &[u8]) -> bool {
        let grows = bytes.len() > self.size;
        if grows {
            *self = Room::new(device, bytes.len().next_power_of_two(), self.usage);
        }
        if !bytes.is_empty() {
            queue.write_buffer(&self.buffer, 0, bytes);
        }
        grows
    }
}

impl Gpu {
    /// Starts the GPU, for a window if there is one. The size is that of the picture that the game
    /// draws, which `show` stretches over the window.
    pub fn new(window: Option<Arc<Window>>, width: u32, height: u32) -> Result<Gpu, String> {
        rune_wgsl_gpu::install();
        let instance = Instance::new(InstanceDescriptor::new_without_display_handle());
        let surface = match &window {
            Some(window) => {
                Some(instance.create_surface(window.clone()).map_err(|why| why.to_string())?)
            }
            None => None,
        };
        let adapter = rune_core::task::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: surface.as_ref(),
            apply_limit_buckets: false,
        }))
        .map_err(|why| why.to_string())?;
        let name = adapter.get_info().name;
        let (device, queue) = rune_core::task::block_on(
            adapter
                .request_device(&DeviceDescriptor { label: Some("lumen"), ..Default::default() }),
        )
        .map_err(|why| why.to_string())?;

        let texture_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("texture"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let numbers_entry = |binding| BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: None,
            },
            count: None,
        };
        let numbers_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("numbers"),
            entries: &[numbers_entry(0), numbers_entry(1)],
        });
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("drawing"),
            bind_group_layouts: &[Some(&texture_layout), Some(&numbers_layout)],
            immediate_size: 0,
        });
        let sampler = |filter| {
            device.create_sampler(&SamplerDescriptor {
                label: Some("lumen"),
                mag_filter: filter,
                min_filter: filter,
                ..Default::default()
            })
        };
        let (nearest, linear) = (sampler(FilterMode::Nearest), sampler(FilterMode::Linear));
        let plain = module(&device, &format!("{}{DRAWING}", crate::shader::PRELUDE));

        let numbers = Room::new(&device, SLOT + MOST_NUMBERS, BufferUsages::UNIFORM);
        let numbers_group = group_numbers(&device, &numbers_layout, &numbers);
        let screen = make_picture(&device, &texture_layout, &nearest, width, height);
        let white = make_picture(&device, &texture_layout, &nearest, 1, 1);
        write_pixels(&queue, &white.texture, [0, 0], [1, 1], &[255; 4]);

        let shown = match (window, surface) {
            (Some(window), Some(surface)) => {
                let size = window.inner_size();
                let (width, height) = (size.width.max(1), size.height.max(1));
                let mut config = surface
                    .get_default_config(&adapter, width, height)
                    .ok_or("the window can't be drawn into with this GPU")?;
                // Lumen's colours are the ones a display expects, so nothing may
                // convert them on the way.
                let formats = surface.get_capabilities(&adapter).formats;
                let as_is = [TextureFormat::Bgra8Unorm, TextureFormat::Rgba8Unorm];
                let format = as_is.into_iter().find(|format| formats.contains(format));
                config.format = format.ok_or("the window has no format that Lumen can draw in")?;
                config.present_mode = PresentMode::AutoVsync;
                surface.configure(&device, &config);
                let pipeline = copying(&device, &texture_layout, config.format);
                Some(Shown { window, surface, config, pipeline })
            }
            _ => None,
        };

        let vertices = Room::new(&device, 1 << 16, BufferUsages::VERTEX);
        let indices = Room::new(&device, 1 << 14, BufferUsages::INDEX);
        Ok(Gpu {
            device,
            queue,
            shown,
            screen,
            white,
            textures: HashMap::new(),
            shaders: HashMap::new(),
            next: 0,
            plain,
            layout,
            texture_layout,
            numbers_layout,
            pipelines: HashMap::new(),
            nearest,
            linear,
            vertices,
            indices,
            numbers,
            numbers_group,
            corners: Vec::new(),
            bytes: Vec::new(),
            name,
        })
    }

    fn new_id(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    /// The surface that a step draws into, and how large it is.
    fn target(&self, target: Option<TextureId>) -> Option<&Picture> {
        match target {
            None => Some(&self.screen),
            Some(target) => self.textures.get(&target),
        }
    }

    fn make_pipeline(&mut self, shader: Option<ShaderId>, blend: Blend) {
        if self.pipelines.contains_key(&(shader, blend)) {
            return;
        }
        let game = shader.and_then(|shader| self.shaders.get(&shader));
        let (module, entry) =
            game.map_or((&self.plain, "lumen_plain"), |module| (module, "lumen_paint"));
        let pipeline = self.device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("drawing"),
            layout: Some(&self.layout),
            vertex: VertexState {
                module,
                entry_point: Some("lumen_corner"),
                compilation_options: Default::default(),
                buffers: &[Some(VertexBufferLayout {
                    array_stride: CORNER as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &[
                        VertexAttribute {
                            format: VertexFormat::Float32x2,
                            offset: 0,
                            shader_location: 0,
                        },
                        VertexAttribute {
                            format: VertexFormat::Float32x2,
                            offset: 8,
                            shader_location: 1,
                        },
                        VertexAttribute {
                            format: VertexFormat::Unorm8x4,
                            offset: 16,
                            shader_location: 2,
                        },
                    ],
                })],
            },
            fragment: Some(FragmentState {
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: PIXELS,
                    blend: Some(mixing(blend)),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        self.pipelines.insert((shader, blend), pipeline);
    }

    /// Puts what a frame needs into the GPU's buffers.
    fn upload(&mut self, frame: &Frame) {
        // The corners are given in the GPU's own units, which run from -1 to 1
        // across whatever is drawn into. Working that out here means a target needs
        // nothing of its own.
        let mut all = std::mem::take(&mut self.corners);
        let draws = || {
            frame.steps.iter().filter_map(|step| match step {
                Step::Draw(draw) => Some((draw, self.target(draw.target)?.size)),
                Step::Clear { .. } => None,
            })
        };
        let scale = |size: [u32; 2]| size.map(|side| 2.0 / side as f32);
        all.resize(frame.vertices.len() * CORNER, 0);
        let size = draws().next().map_or([1, 1], |(_, size)| size);
        put_corners(&mut all, &frame.vertices, scale(size));
        // Hardly ever is there anything of another size in the same frame.
        for (draw, other) in draws().filter(|(_, other)| *other != size) {
            // A draw's corners are its own, and next to each other.
            let indices = &frame.indices[draw.start as usize..draw.end as usize];
            let (Some(first), Some(last)) = (indices.iter().min(), indices.iter().max()) else {
                continue;
            };
            let [first, last] = [*first as usize, *last as usize + 1];
            let bytes = &mut all[first * CORNER..last * CORNER];
            put_corners(bytes, &frame.vertices[first..last], scale(other));
        }
        self.corners = all;
        self.vertices.fill(&self.device, &self.queue, &self.corners);

        self.bytes.resize(frame.indices.len() * 4, 0);
        for (bytes, index) in self.bytes.as_chunks_mut::<4>().0.iter_mut().zip(&frame.indices) {
            *bytes = index.to_ne_bytes();
        }
        self.indices.fill(&self.device, &self.queue, &self.bytes);

        if frame.shades.is_empty() {
            return;
        }
        self.bytes.clear();
        for shade in &frame.shades {
            let start = self.bytes.len();
            self.bytes.extend_from_slice(&shade.time.to_ne_bytes());
            self.bytes.resize(start + SLOT, 0);
            let numbers = &shade.numbers[..shade.numbers.len().min(MOST_NUMBERS)];
            self.bytes.extend_from_slice(numbers);
            self.bytes.resize(start + SLOT + MOST_NUMBERS, 0);
        }
        if self.numbers.fill(&self.device, &self.queue, &self.bytes) {
            self.numbers_group = group_numbers(&self.device, &self.numbers_layout, &self.numbers);
        }
    }
}

/// Writes corners down as the GPU reads them.
fn put_corners(bytes: &mut [u8], corners: &[Vertex], [across, down]: [f32; 2]) {
    for (bytes, corner) in bytes.as_chunks_mut::<CORNER>().0.iter_mut().zip(corners) {
        let [x, y] = corner.position;
        bytes[0..4].copy_from_slice(&(x * across - 1.0).to_ne_bytes());
        bytes[4..8].copy_from_slice(&(1.0 - y * down).to_ne_bytes());
        bytes[8..12].copy_from_slice(&corner.uv[0].to_ne_bytes());
        bytes[12..16].copy_from_slice(&corner.uv[1].to_ne_bytes());
        bytes[16..20].copy_from_slice(&corner.color);
    }
}

fn module(device: &Device, source: &str) -> ShaderModule {
    device.create_shader_module(ShaderModuleDescriptor {
        label: Some("lumen"),
        source: ShaderSource::Wgsl(source.to_owned().into()),
    })
}

fn group_numbers(device: &Device, layout: &BindGroupLayout, numbers: &Room) -> BindGroup {
    let part = |size: usize| {
        BindingResource::Buffer(rune_gpu::BufferBinding {
            buffer: &numbers.buffer,
            offset: 0,
            size: std::num::NonZeroU64::new(size as u64),
        })
    };
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("numbers"),
        layout,
        entries: &[
            BindGroupEntry { binding: 0, resource: part(16) },
            BindGroupEntry { binding: 1, resource: part(MOST_NUMBERS) },
        ],
    })
}

fn group_texture(
    device: &Device,
    layout: &BindGroupLayout,
    view: &TextureView,
    sampler: &Sampler,
) -> BindGroup {
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("texture"),
        layout,
        entries: &[
            BindGroupEntry { binding: 0, resource: BindingResource::TextureView(view) },
            BindGroupEntry { binding: 1, resource: BindingResource::Sampler(sampler) },
        ],
    })
}

fn make_picture(
    device: &Device,
    layout: &BindGroupLayout,
    sampler: &Sampler,
    width: u32,
    height: u32,
) -> Picture {
    let texture = device.create_texture(&TextureDescriptor {
        label: Some("lumen"),
        size: Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: PIXELS,
        usage: TextureUsages::TEXTURE_BINDING
            | TextureUsages::RENDER_ATTACHMENT
            | TextureUsages::COPY_DST
            | TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let group = group_texture(device, layout, &view, sampler);
    Picture { texture, view, group, size: [width, height] }
}

fn write_pixels(queue: &Queue, texture: &Texture, at: [u32; 2], size: [u32; 2], pixels: &[u8]) {
    queue.write_texture(
        TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: Origin3d { x: at[0], y: at[1], z: 0 },
            aspect: TextureAspect::All,
        },
        pixels,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size[0] * 4),
            rows_per_image: Some(size[1]),
        },
        Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
    );
}

/// The arithmetic of a way to mix, which is SDL's.
fn mixing(blend: Blend) -> BlendState {
    let part = |src_factor, dst_factor| BlendComponent {
        src_factor,
        dst_factor,
        operation: BlendOperation::Add,
    };
    let keep = part(BlendFactor::Zero, BlendFactor::One);
    match blend {
        Blend::Alpha => BlendState {
            color: part(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha),
            alpha: part(BlendFactor::One, BlendFactor::OneMinusSrcAlpha),
        },
        Blend::Add => {
            BlendState { color: part(BlendFactor::SrcAlpha, BlendFactor::One), alpha: keep }
        }
        Blend::Multiply => {
            BlendState { color: part(BlendFactor::Zero, BlendFactor::Src), alpha: keep }
        }
        Blend::None => {
            let replace = part(BlendFactor::One, BlendFactor::Zero);
            BlendState { color: replace, alpha: replace }
        }
    }
}

/// What copies the screen into the window.
fn copying(
    device: &Device,
    texture_layout: &BindGroupLayout,
    format: TextureFormat,
) -> RenderPipeline {
    let module = module(
        device,
        r#"
        @group(0) @binding(0) var from: texture_2d<f32>;
        @group(0) @binding(1) var how: sampler;

        struct Corner { @builtin(position) at: vec4f, @location(0) uv: vec2f }

        @vertex
        fn corner(@builtin(vertex_index) index: u32) -> Corner {
            let uv = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
            return Corner(vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
        }

        @fragment
        fn copy(in: Corner) -> @location(0) vec4f {
            return vec4f(textureSample(from, how, in.uv).rgb, 1.0);
        }
        "#,
    );
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("copying"),
        bind_group_layouts: &[Some(texture_layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("copying"),
        layout: Some(&layout),
        vertex: VertexState {
            module: &module,
            entry_point: Some("corner"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some("copy"),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// Starts drawing into a surface, which is first filled with a colour if one is
/// given.
fn begin<'a>(
    encoder: &'a mut rune_gpu::CommandEncoder,
    view: &TextureView,
    clear: Option<Rgba>,
) -> RenderPass<'a> {
    let load = clear.map_or(LoadOp::Load, |color| {
        let [r, g, b, a] = color.map(|channel| f64::from(channel) / 255.0);
        LoadOp::Clear(rune_gpu::Color { r, g, b, a })
    });
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("lumen"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations { load, store: StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

impl Painter for Gpu {
    fn make_texture(
        &mut self,
        width: u32,
        height: u32,
        pixels: Option<&[u8]>,
    ) -> Result<TextureId, String> {
        let most = self.device.limits().max_texture_dimension_2d;
        if width > most || height > most {
            return Err(format!(
                "it is {width}x{height}, and this GPU takes at most {most} pixels a side"
            ));
        }
        let picture =
            make_picture(&self.device, &self.texture_layout, &self.nearest, width, height);
        if let Some(pixels) = pixels {
            write_pixels(&self.queue, &picture.texture, [0, 0], [width, height], pixels);
        }
        let id = TextureId(self.new_id());
        self.textures.insert(id, picture);
        Ok(id)
    }

    fn change_texture(&mut self, texture: TextureId, at: [u32; 2], size: [u32; 2], pixels: &[u8]) {
        if let Some(picture) = self.textures.get(&texture) {
            write_pixels(&self.queue, &picture.texture, at, size, pixels);
        }
    }

    fn set_filter(&mut self, texture: TextureId, filter: Filter) {
        let sampler = if filter == Filter::Linear { &self.linear } else { &self.nearest };
        if let Some(picture) = self.textures.get_mut(&texture) {
            picture.group =
                group_texture(&self.device, &self.texture_layout, &picture.view, sampler);
        }
    }

    fn drop_texture(&mut self, texture: TextureId) {
        self.textures.remove(&texture);
    }

    fn make_shader(&mut self, source: &str) -> Result<ShaderId, String> {
        let id = ShaderId(self.new_id());
        self.shaders.insert(id, module(&self.device, source));
        Ok(id)
    }

    fn drop_shader(&mut self, shader: ShaderId) {
        self.shaders.remove(&shader);
        self.pipelines.retain(|(of, _), _| *of != Some(shader));
    }

    fn resize(&mut self, width: u32, height: u32) {
        self.screen =
            make_picture(&self.device, &self.texture_layout, &self.nearest, width, height);
    }

    fn paint(&mut self, frame: &Frame) {
        if frame.steps.is_empty() {
            return;
        }
        self.upload(frame);
        for step in &frame.steps {
            if let Step::Draw(draw) = step {
                self.make_pipeline(draw.shade.map(|shade| frame.shades[shade].shader), draw.blend);
            }
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut steps = frame.steps.iter().peekable();
        while let Some(first) = steps.peek() {
            let (id, clear) = match first {
                Step::Clear { target, color } => (*target, Some(*color)),
                Step::Draw(draw) => (draw.target, None),
            };
            if clear.is_some() {
                steps.next();
            }
            let target = self.target(id);
            let mut pass = target.map(|target| {
                let mut pass = begin(&mut encoder, &target.view, clear);
                pass.set_vertex_buffer(0, self.vertices.buffer.slice(..));
                pass.set_index_buffer(self.indices.buffer.slice(..), IndexFormat::Uint32);
                pass
            });
            // Everything up to where something else is drawn into.
            while let Some(Step::Draw(draw)) =
                steps.next_if(|step| matches!(step, Step::Draw(draw) if draw.target == id))
            {
                let (Some(pass), Some(target)) = (&mut pass, target) else {
                    continue;
                };
                let texture = match draw.texture {
                    None => Some(&self.white),
                    // A GPU cannot read what it is writing.
                    Some(texture) if draw.target == Some(texture) => None,
                    Some(texture) => self.textures.get(&texture),
                };
                let [width, height] = target.size;
                let bounds = match draw.scissor {
                    None => Some([0, 0, width, height]),
                    Some(area) => area.inside(width, height),
                };
                let (Some(texture), Some([left, top, right, bottom])) = (texture, bounds) else {
                    continue;
                };
                let shader = draw.shade.map(|shade| frame.shades[shade].shader);
                pass.set_pipeline(&self.pipelines[&(shader, draw.blend)]);
                pass.set_bind_group(0, &texture.group, &[]);
                let slot = draw.shade.unwrap_or(0) * (SLOT + MOST_NUMBERS);
                pass.set_bind_group(1, &self.numbers_group, &[slot as u32, (slot + SLOT) as u32]);
                pass.set_scissor_rect(left, top, right - left, bottom - top);
                pass.draw_indexed(draw.start..draw.end, 0, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
    }

    fn show(&mut self, window: [u32; 2]) {
        let Some(shown) = &mut self.shown else { return };
        let [width, height] = window.map(|side| side.max(1));
        if (shown.config.width, shown.config.height) != (width, height) {
            (shown.config.width, shown.config.height) = (width, height);
            shown.surface.configure(&self.device, &shown.config);
        }
        let mut current = shown.surface.get_current_texture();
        if matches!(current, CurrentSurfaceTexture::Outdated | CurrentSurfaceTexture::Lost) {
            shown.surface.configure(&self.device, &shown.config);
            current = shown.surface.get_current_texture();
        }
        // A window that is covered or minimised has nowhere to put a frame.
        let (CurrentSurfaceTexture::Success(current) | CurrentSurfaceTexture::Suboptimal(current)) =
            current
        else {
            return;
        };
        let view = current.texture.create_view(&Default::default());
        // Each pixel of the game is several of the display's. A whole number of them
        // stays sharp.
        let is_whole = width % self.screen.size[0] == 0 && height % self.screen.size[1] == 0;
        let sampler = if is_whole { &self.nearest } else { &self.linear };
        let group = group_texture(&self.device, &self.texture_layout, &self.screen.view, sampler);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = begin(&mut encoder, &view, Some([0, 0, 0, 255]));
            pass.set_pipeline(&shown.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        shown.window.pre_present_notify();
        self.queue.present(current);
    }

    fn pixels(&mut self) -> Result<Vec<u8>, String> {
        let [width, height] = self.screen.size;
        // A GPU copies rows that begin at a multiple of this many bytes.
        let row = (width * 4).next_multiple_of(256);
        let buffer = self.device.create_buffer(&BufferDescriptor {
            label: Some("reading"),
            size: u64::from(row) * u64::from(height),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            TexelCopyTextureInfo {
                texture: &self.screen.texture,
                mip_level: 0,
                origin: Origin3d::ZERO,
                aspect: TextureAspect::All,
            },
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            Extent3d { width, height, depth_or_array_layers: 1 },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(MapMode::Read, |_| {});
        self.device.poll(PollType::wait_indefinitely()).map_err(|why| why.to_string())?;
        let rows = slice.get_mapped_range().map_err(|why| why.to_string())?;
        let rows = rows.chunks_exact(row as usize).flat_map(|line| &line[..width as usize * 4]);
        Ok(rows.copied().collect())
    }

    fn set_vsync(&mut self, enabled: bool) {
        if let Some(shown) = &mut self.shown {
            shown.config.present_mode =
                if enabled { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync };
            shown.surface.configure(&self.device, &shown.config);
        }
    }

    fn describe(&self) -> String {
        self.name.clone()
    }
}
