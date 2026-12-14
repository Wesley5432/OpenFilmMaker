//! Renderer do Studio em wgpu: câmera orbital, alvo offscreen e grade do chão.

mod camera;
mod grid;
mod target;

pub use camera::OrbitCamera;
pub use grid::SceneRenderer;
pub use target::{read_pixels, RenderTarget, COLOR_FORMAT};
