use crate::{OrbitCamera, RenderTarget, COLOR_FORMAT};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniformes {
    inv_view_proj: [[f32; 4]; 4],
    camera: [f32; 4],
    fundo: [f32; 4],
    linha: [f32; 4],
}

/// Cor de fundo da viewport (#2B2D31).
pub const FUNDO_SRGB: [u8; 3] = [0x2B, 0x2D, 0x31];

fn srgb_para_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Desenha a cena (por enquanto: fundo e grade do chão) num `RenderTarget`.
pub struct SceneRenderer {
    pipeline: wgpu::RenderPipeline,
    uniformes: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl SceneRenderer {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("grid.wgsl"));
        let uniformes = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("studio: uniformes da grade"),
            size: std::mem::size_of::<Uniformes>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("studio: grade"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("studio: grade"),
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniformes.as_entire_binding(),
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("studio: grade"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("studio: grade"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        SceneRenderer {
            pipeline,
            uniformes,
            bind_group,
        }
    }

    pub fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        alvo: &RenderTarget,
        cam: &OrbitCamera,
    ) {
        let (w, h) = alvo.size;
        let vp = cam.view_proj(w as f32 / h as f32);
        let fundo = FUNDO_SRGB.map(srgb_para_linear);
        let u = Uniformes {
            inv_view_proj: vp.inverse().to_cols_array_2d(),
            camera: cam.posicao().extend(1.0).to_array(),
            fundo: [fundo[0], fundo[1], fundo[2], 1.0],
            linha: [0.35, 0.36, 0.4, 0.9],
        };
        queue.write_buffer(&self.uniformes, 0, bytemuck::bytes_of(&u));
        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("studio: cena"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &alvo.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: fundo[0] as f64,
                            g: fundo[1] as f64,
                            b: fundo[2] as f64,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([enc.finish()]);
    }
}
