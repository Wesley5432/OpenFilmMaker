//! De onde ler os VPKs: a instalação (só leitura) ou um clone em `vpk_mirror/`.

use crate::DeadlockInstall;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use studio_core::{criar_arquivo_novo, ensure_writable, JobCtx, JobResult, StudioDirs};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModoOrigem {
    Install,
    Clone,
    #[default]
    Auto,
}

const MARGEM: u64 = 1 << 30; // 1 GiB

/// O VPK que será lido e o build do jogo a que ele pertence (o do clone pode ser
/// mais antigo que o da instalação). Use este `build_id` nas chaves de cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpkEmUso {
    pub caminho: PathBuf,
    pub build_id: Option<u64>,
}

fn build_do_clone(dirs: &StudioDirs) -> Option<u64> {
    std::fs::read_to_string(dirs.vpk_mirror().join("build.txt"))
        .ok()?
        .trim()
        .parse()
        .ok()
}

pub fn vpk_em_uso(dirs: &StudioDirs, inst: &DeadlockInstall, modo: ModoOrigem) -> VpkEmUso {
    let clone = dirs.vpk_mirror().join("pak01_dir.vpk");
    let usar_clone = match modo {
        ModoOrigem::Install => false,
        ModoOrigem::Clone => true,
        ModoOrigem::Auto => clone.is_file(),
    };
    if usar_clone {
        VpkEmUso {
            caminho: clone,
            build_id: build_do_clone(dirs),
        }
    } else {
        VpkEmUso {
            caminho: inst.vpk_principal.clone(),
            build_id: inst.build_id,
        }
    }
}

fn texto_build(inst: &DeadlockInstall) -> String {
    inst.build_id.map(|b| b.to_string()).unwrap_or_default()
}

pub fn clone_desatualizado(dirs: &StudioDirs, inst: &DeadlockInstall) -> bool {
    if !dirs.vpk_mirror().join("pak01_dir.vpk").is_file() {
        return false;
    }
    let salvo = std::fs::read_to_string(dirs.vpk_mirror().join("build.txt")).unwrap_or_default();
    salvo.trim() != texto_build(inst)
}

fn vpks_da_origem(inst: &DeadlockInstall) -> std::io::Result<Vec<(PathBuf, u64)>> {
    let pasta = inst.vpk_principal.parent().unwrap_or(Path::new("."));
    let mut v = Vec::new();
    for e in std::fs::read_dir(pasta)? {
        let e = e?;
        let p = e.path();
        let eh_vpk = p
            .extension()
            .map(|x| x.eq_ignore_ascii_case("vpk"))
            .unwrap_or(false);
        if eh_vpk && e.file_type()?.is_file() {
            v.push((p, e.metadata()?.len()));
        }
    }
    v.sort();
    Ok(v)
}

fn copiar_um(
    dirs: &StudioDirs,
    origem: &Path,
    part: &Path,
    ctx: &JobCtx,
    feito: &mut u64,
    total: u64,
) -> JobResult {
    let mut r = std::fs::File::open(origem)?; // só leitura
    let mut w = criar_arquivo_novo(dirs, part)?;
    let mut buf = vec![0u8; 4 << 20];
    loop {
        if ctx.cancelado() {
            return Err("cancelado".into());
        }
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        w.write_all(&buf[..n])?;
        *feito += n as u64;
        ctx.progresso(*feito, total);
    }
    w.sync_all()?;
    Ok(())
}

/// Copia os `*.vpk` de `game/citadel/` para `vpk_mirror/`. Pula os que já têm o mesmo
/// tamanho, checa o espaço antes e não deixa `.part` para trás.
pub fn clonar(
    dirs: &StudioDirs,
    inst: &DeadlockInstall,
    espaco_livre: &dyn Fn(&Path) -> u64,
    ctx: &JobCtx,
) -> JobResult {
    let mirror = dirs.vpk_mirror();
    let arquivos = vpks_da_origem(inst)?;
    // Clone de outro build: o conteúdo pode ter mudado sem mudar o tamanho, então copia
    // tudo de novo. Sem build.txt (clone interrompido), retoma pelo tamanho.
    let build_mudou = std::fs::read_to_string(mirror.join("build.txt"))
        .map(|b| b.trim() != texto_build(inst))
        .unwrap_or(false);
    let falta: Vec<&(PathBuf, u64)> = arquivos
        .iter()
        .filter(|(p, tam)| {
            let destino = mirror.join(p.file_name().unwrap());
            build_mudou
                || std::fs::metadata(destino)
                    .map(|m| m.len() != *tam)
                    .unwrap_or(true)
        })
        .collect();
    let total: u64 = falta.iter().map(|(_, t)| *t).sum();
    let livre = espaco_livre(&mirror);
    if livre < total.saturating_add(MARGEM) {
        return Err(format!(
            "espaço insuficiente: o clone precisa de {} MiB e há {} MiB livres",
            (total + MARGEM) >> 20,
            livre >> 20
        )
        .into());
    }
    let mirror = ensure_writable(dirs, &mirror)?;
    std::fs::create_dir_all(&mirror)?;
    let mut feito = 0u64;
    for (origem, _) in &arquivos {
        let nome = origem.file_name().unwrap().to_string_lossy().into_owned();
        if !falta.iter().any(|(p, _)| p == origem) {
            ctx.log(format!("já existe {nome}"));
            continue;
        }
        let destino = mirror.join(&nome);
        let part = mirror.join(format!("{nome}.part"));
        if let Err(e) = copiar_um(dirs, origem, &part, ctx, &mut feito, total) {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
        std::fs::rename(&part, &destino)?;
        ctx.log(format!("copiado {nome}"));
    }
    let _ = std::fs::remove_file(mirror.join("build.txt")); // invalida antes de escrever
    let mut b = criar_arquivo_novo(dirs, &mirror.join("build.txt"))?;
    b.write_all(texto_build(inst).as_bytes())?;
    Ok(())
}

/// Espaço livre no disco que contém `p` (ou o ancestral existente mais próximo).
pub fn espaco_livre_real(p: &Path) -> u64 {
    let mut alvo = p.to_path_buf();
    while !alvo.exists() {
        if !alvo.pop() {
            return 0;
        }
    }
    livre_sistema(&alvo).unwrap_or(0)
}

#[cfg(unix)]
fn livre_sistema(p: &Path) -> Option<u64> {
    let out = std::process::Command::new("df")
        .arg("-Pk")
        .arg(p)
        .output()
        .ok()?;
    let texto = String::from_utf8_lossy(&out.stdout);
    let linha = texto.lines().nth(1)?;
    let kib: u64 = linha.split_whitespace().nth(3)?.parse().ok()?;
    Some(kib * 1024)
}

#[cfg(windows)]
fn livre_sistema(p: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            dir: *const u16,
            livre: *mut u64,
            total: *mut u64,
            total_livre: *mut u64,
        ) -> i32;
    }
    let largo: Vec<u16> = p
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let (mut livre, mut total, mut total_livre) = (0u64, 0u64, 0u64);
    // SAFETY: ponteiros válidos para a duração da chamada; string terminada em zero.
    let ok =
        unsafe { GetDiskFreeSpaceExW(largo.as_ptr(), &mut livre, &mut total, &mut total_livre) };
    (ok != 0).then_some(livre)
}
