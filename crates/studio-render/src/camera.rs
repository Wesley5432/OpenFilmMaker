use glam::{Mat4, Vec3, Vec4};

/// Câmera que gira em volta de um alvo (estilo SFM/Blender).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OrbitCamera {
    pub alvo: Vec3,
    pub distancia: f32,
    /// Radianos, em volta do eixo Y.
    pub yaw: f32,
    /// Radianos; negativo olha para baixo.
    pub pitch: f32,
    /// Campo de visão vertical em radianos.
    pub fov_y: f32,
}

const PITCH_MAX: f32 = 89.0 * std::f32::consts::PI / 180.0;
pub const NEAR: f32 = 0.05;

impl Default for OrbitCamera {
    fn default() -> Self {
        OrbitCamera {
            alvo: Vec3::ZERO,
            distancia: 10.0,
            yaw: 0.6,
            pitch: -0.45,
            fov_y: 50f32.to_radians(),
        }
    }
}

impl OrbitCamera {
    pub fn posicao(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        // pitch negativo = câmera acima do alvo olhando para baixo
        self.alvo + self.distancia * Vec3::new(cp * sy, -sp, cp * cy)
    }

    pub fn view(&self) -> Mat4 {
        Mat4::look_at_rh(self.posicao(), self.alvo, Vec3::Y)
    }

    /// Projeção perspectiva com Z invertido e plano distante no infinito.
    pub fn proj(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_infinite_reverse_rh(self.fov_y, aspect.max(1e-4), NEAR)
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        self.proj(aspect) * self.view()
    }

    pub fn orbitar(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx;
        self.pitch = (self.pitch - dy).clamp(-PITCH_MAX, PITCH_MAX);
    }

    pub fn zoom(&mut self, passos: f32) {
        self.distancia = (self.distancia * 0.9f32.powf(passos)).clamp(0.1, 10_000.0);
    }

    /// Move o alvo no plano da tela; `dx`/`dy` em frações da altura da tela.
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let inv = self.view().inverse();
        let direita = (inv * Vec4::X).truncate();
        let cima = (inv * Vec4::Y).truncate();
        let escala = self.distancia * (self.fov_y * 0.5).tan() * 2.0;
        self.alvo += (-direita * dx + cima * dy) * escala;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pitch_limitado() {
        let mut c = OrbitCamera::default();
        c.orbitar(0.0, 1000.0);
        assert!(c.pitch.abs() <= PITCH_MAX + 1e-6);
        c.orbitar(0.0, -1000.0);
        assert!(c.pitch.abs() <= PITCH_MAX + 1e-6);
    }

    #[test]
    fn zoom_limitado() {
        let mut c = OrbitCamera::default();
        c.zoom(10_000.0);
        assert!(c.distancia >= 0.1);
        c.zoom(-10_000.0);
        assert!(c.distancia <= 10_000.0);
    }

    #[test]
    fn view_proj_ponto_alvo_no_centro() {
        let c = OrbitCamera {
            alvo: Vec3::new(3.0, 1.0, -2.0),
            ..Default::default()
        };
        let clip = c.view_proj(16.0 / 9.0) * c.alvo.extend(1.0);
        let ndc = clip.truncate() / clip.w;
        assert!(ndc.x.abs() < 1e-4 && ndc.y.abs() < 1e-4, "{ndc:?}");
        assert!(
            ndc.z > 0.0 && ndc.z < 1.0,
            "Z invertido: alvo entre near (1) e infinito (0)"
        );
    }

    #[test]
    fn camera_padrao_fica_acima_do_chao() {
        assert!(OrbitCamera::default().posicao().y > 0.0);
    }

    #[test]
    fn pan_move_alvo_sem_mudar_distancia() {
        let mut c = OrbitCamera::default();
        let antes = c.alvo;
        c.pan(0.1, 0.0);
        assert!((c.alvo - antes).length() > 0.0);
        assert!((c.posicao() - c.alvo).length() - c.distancia < 1e-4);
    }
}
