mod app;
mod ferramentas_ui;
mod navegador;
mod tarefas;
mod tema;
mod textos;
mod viewport;
mod workshop_ui;

use eframe::egui;

fn main() -> eframe::Result {
    let opcoes = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title(textos::TITULO_JANELA)
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        textos::TITULO_JANELA,
        opcoes,
        Box::new(|cc| Ok(Box::new(app::StudioApp::new(cc)))),
    )
}
