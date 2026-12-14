use crate::StudioDirs;
use std::fmt;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardError {
    /// O caminho fica fora da raiz do Studio.
    ForaDaRaiz(PathBuf),
    /// O caminho passa por uma pasta `steamapps` (o jogo é só leitura).
    PastaDaSteam(PathBuf),
}

impl fmt::Display for GuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GuardError::ForaDaRaiz(p) => {
                write!(
                    f,
                    "escrita recusada: {} fica fora da pasta do Studio",
                    p.display()
                )
            }
            GuardError::PastaDaSteam(p) => write!(
                f,
                "escrita recusada: {} fica dentro de steamapps (o jogo é só leitura)",
                p.display()
            ),
        }
    }
}

impl std::error::Error for GuardError {}

/// Resolve links simbólicos e `..` mesmo quando o caminho ainda não existe.
/// Anda componente a componente: sempre que o caminho parcial existe, ele é canonizado
/// de novo, então um link depois de um `..` também é seguido.
pub fn resolver_caminho(path: &Path) -> PathBuf {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut out = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            outro => out.push(outro.as_os_str()),
        }
        if let Ok(canon) = out.canonicalize() {
            out = canon;
        }
    }
    out
}

fn tem_steamapps(p: &Path) -> bool {
    p.components().any(|c| match c {
        Component::Normal(s) => s.to_string_lossy().eq_ignore_ascii_case("steamapps"),
        _ => false,
    })
}

/// Devolve o caminho resolvido se puder ser escrito pelo Studio.
pub fn ensure_writable(dirs: &StudioDirs, path: &Path) -> Result<PathBuf, GuardError> {
    let real = resolver_caminho(path);
    if tem_steamapps(&real) || tem_steamapps(path) {
        return Err(GuardError::PastaDaSteam(real));
    }
    let raiz = resolver_caminho(&dirs.root);
    if !real.starts_with(&raiz) {
        return Err(GuardError::ForaDaRaiz(real));
    }
    Ok(real)
}

/// Cria um arquivo novo para escrita dentro da raiz do Studio. Se já existir algo no
/// caminho (inclusive um link simbólico), remove o link em si antes, para nunca escrever
/// no alvo de um link antigo.
pub fn criar_arquivo_novo(dirs: &StudioDirs, path: &Path) -> std::io::Result<std::fs::File> {
    let negar = |e: GuardError| std::io::Error::new(std::io::ErrorKind::PermissionDenied, e);
    // Confere a pasta (o último componente pode ser um link antigo que vamos remover).
    let pasta = path.parent().unwrap_or(Path::new("."));
    let nome = path.file_name().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "caminho sem nome de arquivo",
        )
    })?;
    let path = &ensure_writable(dirs, pasta).map_err(negar)?.join(nome);
    if tem_steamapps(path) {
        return Err(negar(GuardError::PastaDaSteam(path.clone())));
    }
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if meta.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                format!("{} é uma pasta", path.display()),
            ));
        }
        std::fs::remove_file(path)?; // remove o link, não o alvo
    }
    // Depois de remover um link, o caminho resolvido muda: confere de novo.
    let real = ensure_writable(dirs, path).map_err(negar)?;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(real)
}
