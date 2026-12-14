use eframe::{egui, egui_wgpu, wgpu};
use studio_render::{OrbitCamera, RenderTarget, SceneRenderer};

/// Viewport 3D: desenha a cena num alvo offscreen do tamanho do painel e mostra no egui.
#[derive(Default)]
pub struct Viewport {
    camera: OrbitCamera,
    renderer: Option<SceneRenderer>,
    alvo: Option<RenderTarget>,
    textura: Option<egui::TextureId>,
}

impl Viewport {
    pub fn ui(&mut self, ui: &mut egui::Ui, rs: &egui_wgpu::RenderState) {
        let tamanho = ui.available_size();
        let (rect, resp) = ui.allocate_exact_size(tamanho, egui::Sense::click_and_drag());
        self.entrada(ui, &resp, rect);

        let ppp = ui.ctx().pixels_per_point();
        let px = (
            (rect.width() * ppp).round().max(1.0) as u32,
            (rect.height() * ppp).round().max(1.0) as u32,
        );
        let renderer = self
            .renderer
            .get_or_insert_with(|| SceneRenderer::new(&rs.device));
        if self.alvo.as_ref().map(|a| a.size) != Some(px) {
            let alvo = RenderTarget::new(&rs.device, px.0, px.1);
            let mut egui_r = rs.renderer.write();
            match self.textura {
                Some(id) => egui_r.update_egui_texture_from_wgpu_texture(
                    &rs.device,
                    &alvo.view,
                    wgpu::FilterMode::Linear,
                    id,
                ),
                None => {
                    self.textura = Some(egui_r.register_native_texture(
                        &rs.device,
                        &alvo.view,
                        wgpu::FilterMode::Linear,
                    ))
                }
            }
            self.alvo = Some(alvo);
        }
        let alvo = self.alvo.as_ref().expect("alvo criado acima");
        renderer.render(&rs.device, &rs.queue, alvo, &self.camera);
        if let Some(id) = self.textura {
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter().image(id, rect, uv, egui::Color32::WHITE);
        }
    }

    /// Botão esquerdo gira, do meio move, roda dá zoom.
    fn entrada(&mut self, ui: &egui::Ui, resp: &egui::Response, rect: egui::Rect) {
        let d = resp.drag_delta();
        if resp.dragged_by(egui::PointerButton::Primary) {
            self.camera.orbitar(d.x * 0.01, d.y * 0.01);
        } else if resp.dragged_by(egui::PointerButton::Middle) {
            let h = rect.height().max(1.0);
            self.camera.pan(d.x / h, d.y / h);
        }
        if resp.hovered() {
            let rolagem = ui.input(|i| i.smooth_scroll_delta.y);
            if rolagem != 0.0 {
                self.camera.zoom(rolagem / 50.0);
            }
        }
    }
}
