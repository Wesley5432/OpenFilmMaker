use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use studio_core::StudioDirs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ferramenta {
    Python,
    Source2Viewer,
    Ffmpeg,
    Blender,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origem {
    Sistema,
    PastaTools,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolInfo {
    pub ferramenta: Ferramenta,
    pub exe: PathBuf,
    pub versao: Option<String>,
    pub origem: Origem,
}

impl Ferramenta {
    pub const TODAS: [Ferramenta; 4] = [
        Ferramenta::Python,
        Ferramenta::Source2Viewer,
        Ferramenta::Ffmpeg,
        Ferramenta::Blender,
    ];

    /// Nome da subpasta em `tools/` (o Blender nunca é instalado lá).
    pub fn pasta_tools(self) -> Option<&'static str> {
        match self {
            Ferramenta::Python => Some("python"),
            Ferramenta::Source2Viewer => Some("source2viewer"),
            Ferramenta::Ffmpeg => Some("ffmpeg"),
            Ferramenta::Blender => None,
        }
    }

    pub fn nomes_exe(self) -> &'static [&'static str] {
        if cfg!(windows) {
            match self {
                Ferramenta::Python => &["python.exe", "python3.exe"],
                Ferramenta::Source2Viewer => &["Source2Viewer-CLI.exe"],
                Ferramenta::Ffmpeg => &["ffmpeg.exe"],
                Ferramenta::Blender => &["blender.exe"],
            }
        } else {
            match self {
                Ferramenta::Python => &["python3", "python"],
                Ferramenta::Source2Viewer => &["Source2Viewer-CLI"],
                Ferramenta::Ffmpeg => &["ffmpeg"],
                Ferramenta::Blender => &["blender"],
            }
        }
    }

    fn arg_versao(self) -> &'static str {
        match self {
            Ferramenta::Ffmpeg => "-version",
            _ => "--version",
        }
    }
}

/// Primeiro número no formato `x.y` ou `x.y.z` do texto.
pub fn extrair_versao(texto: &str) -> Option<String> {
    for palavra in texto.split_whitespace() {
        let v: String = palavra
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let v = v.trim_end_matches('.');
        let partes: Vec<&str> = v.split('.').collect();
        if partes.len() >= 2 && partes.iter().all(|p| !p.is_empty()) {
            return Some(v.to_string());
        }
    }
    None
}

fn ler_versao(f: Ferramenta, exe: &Path) -> Option<String> {
    // ETXTBSY (26): o arquivo ainda está aberto para escrita por outro processo ou
    // thread (por exemplo, logo depois de ser extraído, ou durante o fork de outro
    // teste paralelo, que herda o fd). Espera um pouco e tenta de novo.
    const ETXTBSY: i32 = 26;
    let mut tentativas = 0;
    let out = loop {
        match Command::new(exe).arg(f.arg_versao()).output() {
            Err(e) if cfg!(unix) && e.raw_os_error() == Some(ETXTBSY) && tentativas < 20 => {
                tentativas += 1;
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            r => break r.ok()?,
        }
    };
    let mut texto = String::from_utf8_lossy(&out.stdout).into_owned();
    texto.push('\n');
    texto.push_str(&String::from_utf8_lossy(&out.stderr));
    let primeira_util = texto.lines().find(|l| extrair_versao(l).is_some())?;
    extrair_versao(primeira_util)
}

fn versao_aceita(f: Ferramenta, versao: &Option<String>) -> bool {
    if f != Ferramenta::Python {
        return true;
    }
    let Some(v) = versao else { return false };
    let mut it = v.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    let (maior, menor) = (it.next().unwrap_or(0), it.next().unwrap_or(0));
    (maior, menor) >= (3, 10)
}

fn procurar_em(pasta: &Path, nomes: &[&str], profundidade: u32) -> Option<PathBuf> {
    for n in nomes {
        let p = pasta.join(n);
        if p.is_file() {
            return Some(p);
        }
    }
    if profundidade == 0 {
        return None;
    }
    let mut subpastas: Vec<PathBuf> = std::fs::read_dir(pasta)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    subpastas.sort();
    subpastas
        .into_iter()
        .find_map(|d| procurar_em(&d, nomes, profundidade - 1))
}

fn caminhos_conhecidos(f: Ferramenta) -> Vec<PathBuf> {
    let mut v = Vec::new();
    if f != Ferramenta::Blender {
        return v;
    }
    if cfg!(windows) {
        for base in [
            "C:\\Program Files\\Blender Foundation",
            "C:\\Program Files (x86)\\Blender Foundation",
        ] {
            if let Ok(rd) = std::fs::read_dir(base) {
                let mut dirs: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
                dirs.sort();
                dirs.reverse(); // versão mais nova primeiro
                v.extend(dirs.into_iter().map(|d| d.join("blender.exe")));
            }
        }
    } else {
        v.push(PathBuf::from("/usr/bin/blender"));
        v.push(PathBuf::from("/usr/local/bin/blender"));
        v.push(PathBuf::from("/snap/bin/blender"));
    }
    v
}

fn candidato(f: Ferramenta, exe: PathBuf, origem: Origem) -> Option<ToolInfo> {
    let versao = ler_versao(f, &exe);
    versao_aceita(f, &versao).then_some(ToolInfo {
        ferramenta: f,
        exe,
        versao,
        origem,
    })
}

/// Procura a ferramenta: `tools/<nome>/`, depois o PATH, depois caminhos conhecidos.
/// `path_env = None` usa a variável PATH real.
pub fn detectar(dirs: &StudioDirs, f: Ferramenta, path_env: Option<&OsStr>) -> Option<ToolInfo> {
    let nomes = f.nomes_exe();
    if let Some(sub) = f.pasta_tools() {
        if let Some(exe) = procurar_em(&dirs.tools().join(sub), nomes, 3) {
            if let Some(info) = candidato(f, exe, Origem::PastaTools) {
                return Some(info);
            }
        }
    }
    let path_var = match path_env {
        Some(p) => Some(p.to_os_string()),
        None => std::env::var_os("PATH"),
    };
    if let Some(pv) = path_var {
        for pasta in std::env::split_paths(&pv) {
            if let Some(exe) = procurar_em(&pasta, nomes, 0) {
                if let Some(info) = candidato(f, exe, Origem::Sistema) {
                    return Some(info);
                }
            }
        }
    }
    caminhos_conhecidos(f)
        .into_iter()
        .filter(|p| p.is_file())
        .find_map(|exe| candidato(f, exe, Origem::Sistema))
}
