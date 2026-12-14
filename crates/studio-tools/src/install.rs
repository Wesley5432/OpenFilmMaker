//! Baixa, confere (SHA-256) e extrai uma ferramenta em `tools/<pasta>/`.

use crate::detect::{detectar, Ferramenta, ToolInfo};
use crate::manifest::{Formato, Pacote};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use studio_core::{criar_arquivo_novo, ensure_writable, JobCtx, StudioDirs};

pub type Erro = Box<dyn std::error::Error + Send + Sync>;

pub trait Baixador {
    fn baixar(&self, url: &str, destino: &mut dyn Write, ctx: &JobCtx) -> Result<(), Erro>;
}

/// Download HTTPS de verdade (ureq).
pub struct BaixadorHttp;

impl Baixador for BaixadorHttp {
    fn baixar(&self, url: &str, destino: &mut dyn Write, ctx: &JobCtx) -> Result<(), Erro> {
        let mut resp = ureq::get(url).call()?;
        let total: u64 = resp
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let mut leitor = resp.body_mut().as_reader();
        let mut buf = vec![0u8; 1 << 16];
        let mut feito = 0u64;
        loop {
            if ctx.cancelado() {
                return Err("download cancelado".into());
            }
            let n = leitor.read(&mut buf)?;
            if n == 0 {
                break;
            }
            destino.write_all(&buf[..n])?;
            feito += n as u64;
            ctx.progresso(feito, total);
        }
        Ok(())
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_arquivo(p: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex(&h.finalize()))
}

#[cfg(unix)]
fn tornar_executavel(p: &Path, modo: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(modo))
}
#[cfg(not(unix))]
fn tornar_executavel(_: &Path, _: u32) -> std::io::Result<()> {
    Ok(())
}

fn extrair_zip(dirs: &StudioDirs, arquivo: &Path, destino: &Path) -> Result<(), Erro> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(arquivo)?)?;
    for i in 0..zip.len() {
        let mut entrada = zip.by_index(i)?;
        // `enclosed_name` recusa caminhos absolutos e com `..` (zip slip).
        let rel = entrada
            .enclosed_name()
            .ok_or_else(|| format!("caminho inválido no zip: {}", entrada.name()))?;
        let alvo = destino.join(rel);
        if entrada.is_dir() {
            std::fs::create_dir_all(ensure_writable(dirs, &alvo)?)?;
            continue;
        }
        if let Some(pai) = alvo.parent() {
            std::fs::create_dir_all(ensure_writable(dirs, pai)?)?;
        }
        let mut f = criar_arquivo_novo(dirs, &alvo)?;
        std::io::copy(&mut entrada, &mut f)?;
        if let Some(modo) = entrada.unix_mode() {
            tornar_executavel(&alvo, modo & 0o777)?;
        }
    }
    Ok(())
}

fn extrair_gz(dirs: &StudioDirs, arquivo: &Path, destino: &Path, exe: &str) -> Result<(), Erro> {
    std::fs::create_dir_all(ensure_writable(dirs, destino)?)?;
    let alvo = destino.join(exe);
    let mut leitor = flate2::read::GzDecoder::new(std::fs::File::open(arquivo)?);
    let mut f = criar_arquivo_novo(dirs, &alvo)?;
    std::io::copy(&mut leitor, &mut f)?;
    drop(f);
    tornar_executavel(&alvo, 0o755)?;
    Ok(())
}

fn limpar(caminhos: &[&Path]) {
    for p in caminhos {
        let _ = std::fs::remove_dir_all(p);
        let _ = std::fs::remove_file(p);
    }
}

/// Instala o pacote em `tools/<pasta>/`. Em qualquer erro, nada fica em `tools/<pasta>/`
/// (uma versão anterior que já estava lá é mantida) nem em `tools/.tmp/`.
pub fn instalar(
    dirs: &StudioDirs,
    p: &Pacote,
    baixar: &dyn Baixador,
    ctx: &JobCtx,
) -> Result<ToolInfo, Erro> {
    let pasta = p
        .ferramenta
        .pasta_tools()
        .ok_or("esta ferramenta não é instalada pelo Studio")?;
    let tmp_raiz = ensure_writable(dirs, &dirs.tools().join(".tmp"))?;
    std::fs::create_dir_all(&tmp_raiz)?;
    let part = tmp_raiz.join(format!("{pasta}.part"));
    let extraido = tmp_raiz.join(pasta);
    let antigo = tmp_raiz.join(format!("{pasta}.antigo"));
    limpar(&[&part, &extraido, &antigo]);

    let resultado = (|| -> Result<(), Erro> {
        ctx.log(format!("baixando {}", p.url));
        {
            let mut f = criar_arquivo_novo(dirs, &part)?;
            baixar.baixar(p.url, &mut f, ctx)?;
            f.sync_all()?;
        }
        let hash = sha256_arquivo(&part)?;
        if !hash.eq_ignore_ascii_case(p.sha256) {
            return Err(
                format!("SHA-256 não confere: esperado {}, obtido {hash}", p.sha256).into(),
            );
        }
        ctx.log("hash conferido, extraindo");
        match p.formato {
            Formato::Zip => extrair_zip(dirs, &part, &extraido)?,
            Formato::Gz => extrair_gz(dirs, &part, &extraido, p.exe_relativo)?,
        }
        let exe = extraido.join(p.exe_relativo);
        if !exe.is_file() {
            return Err(format!("{} não veio no pacote", p.exe_relativo).into());
        }
        // Zips feitos no Windows não trazem o bit de execução.
        tornar_executavel(&exe, 0o755)?;
        Ok(())
    })();
    if let Err(e) = resultado {
        limpar(&[&part, &extraido]);
        return Err(e);
    }
    let _ = std::fs::remove_file(&part);

    // Troca a versão antiga pela nova, confere se a nova responde a --version e só então
    // apaga a antiga. Se a nova não responder, a antiga volta para o lugar.
    let final_ = match ensure_writable(dirs, &dirs.tools().join(pasta)) {
        Ok(f) => f,
        Err(e) => {
            limpar(&[&extraido]);
            return Err(e.into());
        }
    };
    let restaurar = |final_: &Path| {
        limpar(&[final_]);
        if antigo.exists() {
            let _ = std::fs::rename(&antigo, final_);
        }
    };
    if final_.exists() {
        if let Err(e) = std::fs::rename(&final_, &antigo) {
            limpar(&[&extraido]);
            return Err(e.into());
        }
    }
    if let Err(e) = std::fs::rename(&extraido, &final_) {
        limpar(&[&extraido]);
        restaurar(&final_);
        return Err(e.into());
    }
    let vazio = std::ffi::OsString::new();
    let info = detectar(dirs, p.ferramenta, Some(&vazio))
        .filter(|i| i.origem == crate::Origem::PastaTools && i.versao.is_some());
    match info {
        Some(info) => {
            limpar(&[&antigo]);
            Ok(info)
        }
        None => {
            restaurar(&final_);
            Err(format!(
                "{:?} foi extraído mas não respondeu a --version; a versão anterior foi mantida",
                p.ferramenta
            )
            .into())
        }
    }
}

/// Atalho: o pacote desta máquina para a ferramenta, se existir.
pub fn instalar_ferramenta(
    dirs: &StudioDirs,
    f: Ferramenta,
    baixar: &dyn Baixador,
    ctx: &JobCtx,
) -> Result<ToolInfo, Erro> {
    let p = crate::manifest::pacote_para(f)
        .ok_or("não há pacote desta ferramenta para este sistema")?;
    instalar(dirs, p, baixar, ctx)
}
