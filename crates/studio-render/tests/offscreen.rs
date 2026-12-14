use studio_render::{read_pixels, OrbitCamera, RenderTarget, SceneRenderer};

fn dispositivo() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = [true, false].into_iter().find_map(|fallback| {
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            force_fallback_adapter: fallback,
            ..Default::default()
        }))
        .ok()
    })?;
    eprintln!("adaptador: {:?}", adapter.get_info());
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
}

#[test]
fn grade_renderiza() {
    let Some((device, queue)) = dispositivo() else {
        // No CI (STUDIO_EXIGE_GPU=1) há adaptador por software: pular lá seria esconder erro.
        assert!(
            std::env::var_os("STUDIO_EXIGE_GPU").is_none(),
            "nenhum adaptador wgpu encontrado"
        );
        eprintln!("sem adaptador de GPU: teste pulado");
        return;
    };
    let alvo = RenderTarget::new(&device, 64, 64);
    let r = SceneRenderer::new(&device);
    r.render(&device, &queue, &alvo, &OrbitCamera::default());
    let px = read_pixels(&device, &queue, &alvo);
    assert_eq!(px.len(), 64 * 64 * 4);
    let fundo: [u8; 3] = [0x2B, 0x2D, 0x31];
    for (i, c) in fundo.iter().enumerate() {
        assert!(
            (px[i] as i32 - *c as i32).abs() <= 2,
            "canto superior: {:?}",
            &px[..4]
        );
    }
    let tem_vermelho = px.chunks(4).any(|p| p[0] > 150 && p[1] < 80);
    assert!(tem_vermelho, "eixo X (vermelho) não apareceu");
}
