//! Contesto wgpu e utilità comuni.
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// Ultimo errore della scheda grafica: viene mostrato nel registro invece di chiudere l'app.
pub static LAST: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
#[derive(Clone)]
pub struct Gpu { pub dev: Arc<wgpu::Device>, pub q: Arc<wgpu::Queue>, pub name: String, pub soft: bool }
pub struct Tex { pub tex: wgpu::Texture, pub view: wgpu::TextureView, pub w: u32, pub h: u32 }

impl Gpu {
    pub fn headless() -> Result<Gpu, String> {
        let inst = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY), ..Default::default() });
        let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).ok_or("nessuna scheda grafica compatibile (serve Vulkan o DirectX 12)")?;
        let (d, q) = pollster::block_on(ad.request_device(&device_desc(&ad), None)).map_err(|e| e.to_string())?;
        Ok(Gpu::from(Arc::new(d), Arc::new(q), &ad.get_info()))
    }
    pub fn from(dev: Arc<wgpu::Device>, q: Arc<wgpu::Queue>, i: &wgpu::AdapterInfo) -> Gpu { dev.on_uncaptured_error(Box::new(|e| { eprintln!("errore GPU: {e}"); *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some(e.to_string()); })); Gpu { dev, q, name: format!("{} ({:?})", i.name, i.backend), soft: i.device_type == wgpu::DeviceType::Cpu } }
    pub fn tex2d(&self, w: u32, h: u32, f: wgpu::TextureFormat, u: wgpu::TextureUsages, mips: u32, samples: u32) -> wgpu::Texture {
        self.dev.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w.max(1), height: h.max(1), depth_or_array_layers: 1 }, mip_level_count: mips, sample_count: samples, dimension: wgpu::TextureDimension::D2, format: f, usage: u, view_formats: &[] })
    }
    pub fn target(&self, w: u32, h: u32, f: wgpu::TextureFormat, u: wgpu::TextureUsages) -> Tex { let tex = self.tex2d(w, h, f, u, 1, 1); let view = tex.create_view(&Default::default()); Tex { tex, view, w: w.max(1), h: h.max(1) } }
    pub fn upload8(&self, w: u32, h: u32, px: &[u8], mips: bool) -> Tex {
        let n = if mips { 32 - w.max(h).leading_zeros() } else { 1 }; let t = self.tex2d(w, h, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST, n, 1);
        let mut cur = px.to_vec(); let (mut cw, mut ch) = (w, h);
        for l in 0..n { self.q.write_texture(wgpu::TexelCopyTextureInfo { texture: &t, mip_level: l, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All }, &cur, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(cw * 4), rows_per_image: None }, wgpu::Extent3d { width: cw, height: ch, depth_or_array_layers: 1 });
            if l + 1 < n { let (nw, nh) = ((cw / 2).max(1), (ch / 2).max(1)); let mut o = vec![0u8; (nw * nh * 4) as usize]; for y in 0..nh { for x in 0..nw { let mut s = [0f32; 4]; for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] { let i = (((y * 2 + dy).min(ch - 1) * cw + (x * 2 + dx).min(cw - 1)) * 4) as usize; let a = cur[i + 3] as f32 + 0.01; for c in 0..3 { s[c] += cur[i + c] as f32 * a; } s[3] += a; } let j = ((y * nw + x) * 4) as usize; for c in 0..3 { o[j + c] = (s[c] / s[3]) as u8; } o[j + 3] = (s[3] / 4.0) as u8; } } cur = o; cw = nw; ch = nh; } }
        let view = t.create_view(&Default::default()); Tex { tex: t, view, w, h }
    }
    pub fn uni<T: bytemuck::Pod>(&self, v: &[T]) -> wgpu::Buffer { self.dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(v), usage: wgpu::BufferUsages::UNIFORM }) }
    pub fn buf<T: bytemuck::Pod>(&self, v: &[T], u: wgpu::BufferUsages) -> wgpu::Buffer { self.dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: if v.is_empty() { &[0u8; 16] } else { bytemuck::cast_slice(v) }, usage: u }) }
    pub fn enc(&self) -> wgpu::CommandEncoder { self.dev.create_command_encoder(&Default::default()) }
    /// Compila WGSL e restituisce l'errore leggibile invece di andare in panico.
    pub fn shader(&self, src: &str) -> Result<wgpu::ShaderModule, String> {
        self.dev.push_error_scope(wgpu::ErrorFilter::Validation); let m = self.dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(src.into()) });
        match pollster::block_on(self.dev.pop_error_scope()) { Some(e) => Err(e.to_string()), None => Ok(m) }
    }
    pub fn compute(&self, src: &str, entry: &str, layout: Option<&wgpu::PipelineLayout>) -> Result<wgpu::ComputePipeline, String> {
        let m = self.shader(src)?; self.dev.push_error_scope(wgpu::ErrorFilter::Validation);
        let p = self.dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout, module: &m, entry_point: Some(entry), compilation_options: Default::default(), cache: None });
        match pollster::block_on(self.dev.pop_error_scope()) { Some(e) => Err(e.to_string()), None => Ok(p) }
    }
    /// Legge una texture RGBA8 (o RGBA16F, convertita) dalla GPU.
    pub fn read(&self, t: &wgpu::Texture) -> Vec<u8> {
        let (w, h) = (t.width(), t.height()); let half = t.format() == wgpu::TextureFormat::Rgba16Float; let bpp = if half { 8 } else { 4 }; let row = (w * bpp).div_ceil(256) * 256;
        let b = self.dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false }); let mut e = self.enc();
        e.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &b, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }); self.q.submit([e.finish()]);
        let s = b.slice(..); s.map_async(wgpu::MapMode::Read, |_| {}); self.dev.poll(wgpu::Maintain::Wait); let d = s.get_mapped_range(); let mut o = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h { let r = &d[(y * row) as usize..][..(w * bpp) as usize]; if half { for c in r.chunks(2) { o.push((from_f16(u16::from_le_bytes([c[0], c[1]])).clamp(0.0, 1.0) * 255.0 + 0.5) as u8); } } else { o.extend_from_slice(r); } } if t.format() == wgpu::TextureFormat::Bgra8Unorm { for c in o.chunks_mut(4) { c.swap(0, 2); } } o
    }
}
pub fn device_desc(ad: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    let l = ad.limits(); let mut lim = wgpu::Limits::default(); lim.max_texture_dimension_2d = l.max_texture_dimension_2d.min(8192); lim.max_storage_textures_per_shader_stage = l.max_storage_textures_per_shader_stage.min(8); lim.max_buffer_size = l.max_buffer_size.min(1 << 30); lim.max_storage_buffer_binding_size = l.max_storage_buffer_binding_size.min(1 << 28);
    wgpu::DeviceDescriptor { label: Some("fucina"), required_features: ad.features() & (wgpu::Features::FLOAT32_FILTERABLE | wgpu::Features::TIMESTAMP_QUERY), required_limits: lim, memory_hints: Default::default() }
}
pub fn f16(x: f32) -> u16 { let b = x.to_bits(); let s = ((b >> 16) & 0x8000) as u16; let e = ((b >> 23) & 255) as i32 - 112; let m = b & 0x7fffff; if e <= 0 { if e < -10 { return s; } let m = m | 0x800000; let sh = 14 - e; return s | ((m >> sh) + ((m >> (sh - 1)) & 1)) as u16; } if e >= 31 { return s | 0x7bff; } s | (((e as u32) << 10) + (m >> 13) + ((m >> 12) & 1)) as u16 }
pub fn from_f16(h: u16) -> f32 { let s = if h & 0x8000 != 0 { -1.0 } else { 1.0 }; let e = ((h >> 10) & 31) as i32; let m = (h & 1023) as f32; s * if e == 0 { m * 2f32.powi(-24) } else if e == 31 { 65504.0 } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) } }
pub fn png(w: u32, h: u32, px: &[u8]) -> Vec<u8> { let mut o = vec![]; { let mut e = png::Encoder::new(&mut o, w, h); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight); e.set_compression(png::Compression::Fast); e.write_header().unwrap().write_image_data(px).unwrap(); } o }
pub fn unpng(d: &[u8]) -> Result<(u32, u32, Vec<u8>), String> { let mut dc = png::Decoder::new(d); dc.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16); let mut r = dc.read_info().map_err(|e| e.to_string())?; let mut b = vec![0; r.output_buffer_size()]; let i = r.next_frame(&mut b).map_err(|e| e.to_string())?; let b = &b[..i.buffer_size()]; let o = match i.color_type { png::ColorType::Rgba => b.to_vec(), png::ColorType::Rgb => b.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(), png::ColorType::Grayscale => b.iter().flat_map(|c| [*c, *c, *c, 255]).collect(), png::ColorType::GrayscaleAlpha => b.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(), _ => return Err("formato PNG non supportato".into()) }; Ok((i.width, i.height, o)) }
