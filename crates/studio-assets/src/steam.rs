//! Localiza o Deadlock nas bibliotecas da Steam (só leitura).

use crate::vdf::parse_vdf;
use std::path::{Path, PathBuf};

pub const DEADLOCK_APPID: u32 = 1422450;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadlockInstall {
    /// `.../steamapps/common/Deadlock`
    pub pasta_app: PathBuf,
    /// `.../game/citadel/pak01_dir.vpk`
    pub vpk_principal: PathBuf,
    pub build_id: Option<u64>,
}

fn vpk_de(pasta_app: &Path) -> PathBuf {
    pasta_app.join("game").join("citadel").join("pak01_dir.vpk")
}

fn ler_manifesto(steamapps: &Path) -> Option<(String, Option<u64>)> {
    let texto =
        std::fs::read_to_string(steamapps.join(format!("appmanifest_{DEADLOCK_APPID}.acf")))
            .ok()?;
    let raiz = parse_vdf(&texto).ok()?;
    let st = raiz.get("AppState")?;
    let installdir = st.get("installdir")?.str()?.to_string();
    let build = st
        .get("buildid")
        .and_then(|b| b.str())
        .and_then(|b| b.parse().ok());
    Some((installdir, build))
}

fn em_biblioteca(lib: &Path) -> Option<DeadlockInstall> {
    let steamapps = lib.join("steamapps");
    let (installdir, build_id) = ler_manifesto(&steamapps)?;
    let pasta_app = steamapps.join("common").join(installdir);
    let vpk = vpk_de(&pasta_app);
    vpk.is_file().then_some(DeadlockInstall {
        pasta_app,
        vpk_principal: vpk,
        build_id,
    })
}

fn bibliotecas(raiz: &Path) -> Vec<(PathBuf, bool)> {
    let mut libs = Vec::new();
    let arq = raiz.join("steamapps").join("libraryfolders.vdf");
    if let Some(vdf) = std::fs::read_to_string(arq)
        .ok()
        .and_then(|t| parse_vdf(&t).ok())
    {
        if let Some(lf) = vdf.get("libraryfolders") {
            for (_, lib) in lf.itens() {
                let Some(path) = lib.get("path").and_then(|p| p.str()) else {
                    continue;
                };
                let tem = lib
                    .get("apps")
                    .map(|a| a.get(&DEADLOCK_APPID.to_string()).is_some())
                    .unwrap_or(false);
                libs.push((PathBuf::from(path), tem));
            }
        }
    }
    libs
}

/// Procura o Deadlock em cada raiz da Steam: primeiro nas bibliotecas que dizem ter o app,
/// depois em todas, depois na própria raiz.
pub fn encontrar_deadlock(raizes: &[PathBuf]) -> Option<DeadlockInstall> {
    for raiz in raizes {
        let libs = bibliotecas(raiz);
        let ordem = libs
            .iter()
            .filter(|(_, tem)| *tem)
            .chain(libs.iter().filter(|(_, tem)| !*tem))
            .map(|(p, _)| p.clone())
            .chain(std::iter::once(raiz.clone()));
        for lib in ordem {
            if let Some(i) = em_biblioteca(&lib) {
                return Some(i);
            }
        }
    }
    None
}

/// Pasta escolhida à mão: a pasta do app (`Deadlock`) ou `game/citadel`.
pub fn deadlock_em_pasta(pasta: &Path) -> Option<DeadlockInstall> {
    let candidatos = [pasta.to_path_buf(), pasta.join("..").join("..")];
    for c in candidatos {
        let c = c.canonicalize().ok()?;
        let vpk = vpk_de(&c);
        if vpk.is_file() {
            // .../steamapps/common/<app> → manifesto em .../steamapps
            let build_id = c
                .parent()
                .and_then(|common| common.parent())
                .and_then(ler_manifesto)
                .and_then(|(_, b)| b);
            return Some(DeadlockInstall {
                pasta_app: c,
                vpk_principal: vpk,
                build_id,
            });
        }
    }
    None
}

/// Raízes da Steam conhecidas no sistema atual.
pub fn raizes_steam_padrao() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if cfg!(windows) {
        if let Some(p) = steam_path_registro() {
            v.push(p);
        }
        v.push(PathBuf::from("C:\\Program Files (x86)\\Steam"));
    } else if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        v.push(home.join(".steam").join("steam"));
        v.push(home.join(".local").join("share").join("Steam"));
        v.push(
            home.join(".var")
                .join("app")
                .join("com.valvesoftware.Steam")
                .join(".local")
                .join("share")
                .join("Steam"),
        );
    }
    v
}

/// `HKCU\Software\Valve\Steam\SteamPath` via `reg query` (sem crate externa).
fn steam_path_registro() -> Option<PathBuf> {
    let out = std::process::Command::new("reg")
        .args(["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"])
        .output()
        .ok()?;
    let texto = String::from_utf8_lossy(&out.stdout);
    let linha = texto
        .lines()
        .find(|l| l.trim_start().starts_with("SteamPath"))?;
    let valor = linha.split("REG_SZ").nth(1)?.trim();
    (!valor.is_empty()).then(|| PathBuf::from(valor.replace('/', "\\")))
}
