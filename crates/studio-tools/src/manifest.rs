//! Versões fixas das ferramentas que o Studio sabe instalar em `tools/`.
//! O hash é conferido antes de extrair; o teste `manifesto_hashes_conferem` (só com
//! `STUDIO_TESTE_REDE=1`, no CI) baixa cada pacote e confere o SHA-256 daqui.

use crate::Ferramenta;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formato {
    /// Arquivo .zip com uma árvore de pastas.
    Zip,
    /// Um único executável comprimido com gzip.
    Gz,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pacote {
    pub ferramenta: Ferramenta,
    /// `linux-x86_64` ou `windows-x86_64`.
    pub plataforma: &'static str,
    pub versao: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub formato: Formato,
    /// Caminho do executável dentro de `tools/<pasta>/` depois de extrair.
    pub exe_relativo: &'static str,
}

pub const PACOTES: &[Pacote] = &[
    Pacote {
        ferramenta: Ferramenta::Source2Viewer,
        plataforma: "linux-x86_64",
        versao: "21.2",
        url: "https://github.com/ValveResourceFormat/ValveResourceFormat/releases/download/21.2/cli-linux-x64.zip",
        sha256: "e097d2d69854fa28d2ae7bd3698de23fc922f64a89037abedb3ed8b34527f8ba",
        formato: Formato::Zip,
        exe_relativo: "Source2Viewer-CLI",
    },
    Pacote {
        ferramenta: Ferramenta::Source2Viewer,
        plataforma: "windows-x86_64",
        versao: "21.2",
        url: "https://github.com/ValveResourceFormat/ValveResourceFormat/releases/download/21.2/cli-windows-x64.zip",
        sha256: "baf2c34a5d6a7b8424a9f67444823871bdf585f3a3be8d1bd1c2e92974da41ba",
        formato: Formato::Zip,
        exe_relativo: "Source2Viewer-CLI.exe",
    },
    Pacote {
        ferramenta: Ferramenta::Ffmpeg,
        plataforma: "linux-x86_64",
        versao: "6.1.1",
        url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-linux-x64.gz",
        sha256: "bfe8a8fc511530457b528c48d77b5737527b504a3797a9bc4866aeca69c2dffa",
        formato: Formato::Gz,
        exe_relativo: "ffmpeg",
    },
    Pacote {
        ferramenta: Ferramenta::Ffmpeg,
        plataforma: "windows-x86_64",
        versao: "6.1.1",
        url: "https://github.com/eugeneware/ffmpeg-static/releases/download/b6.1.1/ffmpeg-win32-x64.gz",
        sha256: "8883a3dffbd0a16cf4ef95206ea05283f78908dbfb118f73c83f4951dcc06d77",
        formato: Formato::Gz,
        exe_relativo: "ffmpeg.exe",
    },
];

pub fn plataforma_atual() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "linux-x86_64",
        ("windows", "x86_64") => "windows-x86_64",
        _ => "sem-pacote",
    }
}

pub fn carregar_manifesto() -> &'static [Pacote] {
    PACOTES
}

/// Pacote da ferramenta para esta máquina, se houver.
pub fn pacote_para(f: Ferramenta) -> Option<&'static Pacote> {
    PACOTES
        .iter()
        .find(|p| p.ferramenta == f && p.plataforma == plataforma_atual())
}
