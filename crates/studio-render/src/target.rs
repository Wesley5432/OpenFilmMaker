/// Formato de cor do alvo offscreen (o egui amostra como sRGB).
pub const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Textura de cor + profundidade onde a cena é desenhada, de tamanho independente da janela.
pub struct RenderTarget {
    pub color: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub depth: wgpu::TextureView,
    pub size: (u32, u32),
}

impl RenderTarget {
    pub fn new(device: &wgpu::Device, w: u32, h: u32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        let extent = wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("studio: cor"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let depth = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("studio: profundidade"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        RenderTarget {
            view: color.create_view(&Default::default()),
            depth: depth.create_view(&Default::default()),
            color,
            size: (w, h),
        }
    }
}

/// Lê os pixels RGBA do alvo (linhas sem padding). Bloqueia até a GPU terminar.
pub fn read_pixels(device: &wgpu::Device, queue: &wgpu::Queue, alvo: &RenderTarget) -> Vec<u8> {
    let (w, h) = alvo.size;
    let linha = w * 4;
    let alinhado = linha.div_ceil(256) * 256;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("studio: leitura"),
        size: (alinhado * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &alvo.color,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(alinhado),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([enc.finish()]);
    let fatia = buffer.slice(..);
    fatia.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("falha ao esperar a GPU");
    let dados = fatia
        .get_mapped_range()
        .expect("buffer de leitura não mapeado");
    let mut out = Vec::with_capacity((linha * h) as usize);
    for y in 0..h as usize {
        let ini = y * alinhado as usize;
        out.extend_from_slice(&dados[ini..ini + linha as usize]);
    }
    out
}
