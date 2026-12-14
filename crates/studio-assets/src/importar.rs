//! Importa um recurso do VPK para `cache/assets/` chamando o Source2Viewer-CLI.

use std::ffi::OsString;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use studio_core::{ensure_writable, JobCtx, StudioDirs};
use studio_tools::ToolInfo;

type Erro = Box<dyn std::error::Error + Send + Sync>;

/// FNV-1a de 64 bits: chave estável entre versões do Rust (o `DefaultHasher` não é).
fn fnv1a(dados: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in dados {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// `cache/assets/<16 hex>/`, a partir do caminho no VPK e do build do jogo.
pub fn pasta_cache(dirs: &StudioDirs, caminho_vpk: &str, build_id: Option<u64>) -> PathBuf {
    let chave = format!(
        "{caminho_vpk}\n{}",
        build_id.map(|b| b.to_string()).unwrap_or_default()
    );
    dirs.cache()
        .join("assets")
        .join(format!("{:016x}", fnv1a(chave.as_bytes())))
}

/// Argumentos do Source2Viewer-CLI (opções documentadas na versão 14 do
/// ValveResourceFormat: entrada, filtro por caminho, saída e export glTF).
pub fn argumentos_s2v(vpk: &Path, caminho: &str, saida: &Path) -> Vec<OsString> {
    let mut a: Vec<OsString> = vec![
        "-i".into(),
        vpk.as_os_str().to_owned(),
        "-f".into(),
        caminho.into(),
        "-o".into(),
        saida.as_os_str().to_owned(),
    ];
    for s in [
        "--gltf_export_format",
        "glb",
        "--gltf_export_materials",
        "--gltf_textures_adapt",
        "--gltf_export_animations",
    ] {
        a.push(s.into());
    }
    a
}

fn achar_glb(pasta: &Path) -> Option<PathBuf> {
    let mut entradas: Vec<PathBuf> = std::fs::read_dir(pasta)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    entradas.sort();
    for p in &entradas {
        if p.is_file()
            && p.extension()
                .map(|e| e.eq_ignore_ascii_case("glb"))
                .unwrap_or(false)
        {
            return Some(p.clone());
        }
    }
    entradas
        .iter()
        .filter(|p| p.is_dir())
        .find_map(|d| achar_glb(d))
}

/// Lê linhas de um pipe até o fim, aceitando bytes que não são UTF-8 (o .NET no
/// Windows escreve na página de código do console).
fn ler_linhas(
    pipe: impl std::io::Read + Send + 'static,
    erro: bool,
    tx: std::sync::mpsc::Sender<(bool, String)>,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut r = BufReader::new(pipe);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match r.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let linha = String::from_utf8_lossy(&buf).trim_end().to_string();
                    let _ = tx.send((erro, linha));
                }
            }
        }
    })
}

fn rodar_cli(s2v: &ToolInfo, args: &[OsString], ctx: &JobCtx) -> Result<(), Erro> {
    let mut filho = Command::new(&s2v.exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("não foi possível rodar {}: {e}", s2v.exe.display()))?;
    let (tx, rx) = std::sync::mpsc::channel();
    let leitores = [
        ler_linhas(filho.stdout.take().unwrap(), false, tx.clone()),
        ler_linhas(filho.stderr.take().unwrap(), true, tx),
    ];
    let mut ultima_erro = String::new();
    let mut registrar = |(erro, linha): (bool, String)| {
        if erro && !linha.trim().is_empty() {
            ultima_erro = linha.clone();
        }
        ctx.log(linha);
    };
    let status = loop {
        if ctx.cancelado() {
            let _ = filho.kill();
            let _ = filho.wait();
            return Err("importação cancelada".into());
        }
        if let Some(st) = filho.try_wait()? {
            break st;
        }
        if let Ok(msg) = rx.recv_timeout(std::time::Duration::from_millis(50)) {
            registrar(msg);
        }
    };
    for l in leitores {
        let _ = l.join();
    }
    for msg in rx.try_iter() {
        registrar(msg);
    }
    if !status.success() {
        return Err(format!("Source2Viewer-CLI falhou ({status}): {ultima_erro}").into());
    }
    Ok(())
}

/// Importa `caminho` (ex.: `models/heroes_staging/haze/haze.vmdl_c`) e devolve o `.glb`.
/// Se já estiver no cache (`pronto.txt`), não chama o CLI.
pub fn importar(
    dirs: &StudioDirs,
    s2v: &ToolInfo,
    vpk: &Path,
    caminho: &str,
    build_id: Option<u64>,
    ctx: &JobCtx,
) -> Result<PathBuf, Erro> {
    let final_ = ensure_writable(dirs, &pasta_cache(dirs, caminho, build_id))?;
    if final_.join("pronto.txt").is_file() {
        if let Some(glb) = achar_glb(&final_) {
            ctx.log(format!("{caminho}: já está no cache"));
            return Ok(glb);
        }
    }
    let tmp = PathBuf::from(format!("{}.tmp", final_.display()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp)?;
    let nome = Path::new(caminho)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "modelo".into());
    let resultado = (|| -> Result<(), Erro> {
        rodar_cli(
            s2v,
            &argumentos_s2v(vpk, caminho, &tmp.join(format!("{nome}.glb"))),
            ctx,
        )?;
        if achar_glb(&tmp).is_none() {
            return Err(format!("{caminho}: o Source2Viewer-CLI não gerou nenhum .glb").into());
        }
        Ok(())
    })();
    if let Err(e) = resultado {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&final_);
    std::fs::rename(&tmp, &final_)?;
    std::fs::write(final_.join("pronto.txt"), caminho)?;
    achar_glb(&final_).ok_or_else(|| "glb sumiu depois de mover".into())
}
