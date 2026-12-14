use eframe::egui;

/// Aplica o tema escuro do Studio: contraste suave, superfícies distintas e acento azul.
pub fn aplicar(ctx: &egui::Context) {
    let mut visuais = egui::Visuals::dark();
    visuais.panel_fill = egui::Color32::from_rgb(20, 23, 29);
    visuais.window_fill = egui::Color32::from_rgb(27, 31, 39);
    visuais.extreme_bg_color = egui::Color32::from_rgb(14, 16, 21);
    visuais.faint_bg_color = egui::Color32::from_rgb(32, 37, 46);
    visuais.selection.bg_fill = egui::Color32::from_rgb(42, 91, 150);
    visuais.selection.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(126, 181, 245));
    visuais.widgets.active.bg_fill = egui::Color32::from_rgb(48, 91, 137);
    visuais.widgets.hovered.bg_fill = egui::Color32::from_rgb(43, 51, 63);
    visuais.widgets.inactive.bg_fill = egui::Color32::from_rgb(30, 35, 43);
    visuais.widgets.noninteractive.bg_fill = egui::Color32::from_rgb(23, 27, 34);
    visuais.window_corner_radius = egui::CornerRadius::same(8);
    visuais.menu_corner_radius = egui::CornerRadius::same(6);
    ctx.set_visuals(visuais);

    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 7.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.window_margin = egui::Margin::same(12);
    ctx.set_style_of(egui::Theme::Dark, style);
}
