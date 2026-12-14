mod common;
use common::Tmp;
use std::io::Write;
use studio_core::{JobCtx, StudioDirs};
use studio_tools::{
    carregar_manifesto, instalar, sha256_arquivo, Baixador, BaixadorHttp, Erro, Ferramenta,
    Formato, Pacote,
};

/// "Baixa" bytes fixos; opcionalmente para no meio com erro.
struct BaixadorFalso {
    dados: Vec<u8>,
    falhar_no_meio: bool,
}
impl Baixador for BaixadorFalso {
    fn baixar(&self, _url: &str, destino: &mut dyn Write, _ctx: &JobCtx) -> Result<(), Erro> {
        if self.falhar_no_meio {
            destino.write_all(&self.dados[..self.dados.len() / 2])?;
            return Err("conexão caiu".into());
        }
        destino.write_all(&self.dados)?;
        Ok(())
    }
}

fn zip_com(entradas: &[(&str, &[u8], u32)]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        for (nome, dados, modo) in entradas {
            let op = zip::write::SimpleFileOptions::default().unix_permissions(*modo);
            z.start_file(*nome, op).unwrap();
            z.write_all(dados).unwrap();
        }
        z.finish().unwrap();
    }
    buf.into_inner()
}

fn sha(dados: &[u8]) -> &'static str {
    let t = Tmp::new("sha");
    let p = t.0.join("x");
    std::fs::write(&p, dados).unwrap();
    Box::leak(sha256_arquivo(&p).unwrap().into_boxed_str())
}

fn pacote(sha256: &'static str, exe: &'static str) -> Pacote {
    Pacote {
        ferramenta: Ferramenta::Ffmpeg,
        plataforma: "teste",
        versao: "0",
        url: "https://exemplo.invalido/ffmpeg.zip",
        sha256,
        formato: Formato::Zip,
        exe_relativo: exe,
    }
}

fn tmp_vazio(dirs: &StudioDirs) -> bool {
    std::fs::read_dir(dirs.tools().join(".tmp"))
        .map(|mut d| d.next().is_none())
        .unwrap_or(true)
}

#[cfg(unix)]
#[test]
fn instala_zip_com_hash_certo() {
    let t = Tmp::new("inst");
    let dirs = StudioDirs::from_root(t.0.clone());
    let zip = zip_com(&[(
        "bin/ffmpeg",
        b"#!/bin/sh\necho 'ffmpeg version 6.1.1'\n",
        0o755,
    )]);
    let info = instalar(
        &dirs,
        &pacote(sha(&zip), "bin/ffmpeg"),
        &BaixadorFalso {
            dados: zip,
            falhar_no_meio: false,
        },
        &JobCtx::desligado(),
    )
    .unwrap();
    assert!(dirs
        .tools()
        .join("ffmpeg")
        .join("bin")
        .join("ffmpeg")
        .is_file());
    assert_eq!(info.versao.as_deref(), Some("6.1.1"));
    assert!(tmp_vazio(&dirs));
}

#[test]
fn hash_errado_nao_deixa_nada() {
    let t = Tmp::new("hash");
    let dirs = StudioDirs::from_root(t.0.clone());
    let zip = zip_com(&[("bin/ffmpeg", b"x", 0o755)]);
    let r = instalar(
        &dirs,
        &pacote("00".repeat(32).leak(), "bin/ffmpeg"),
        &BaixadorFalso {
            dados: zip,
            falhar_no_meio: false,
        },
        &JobCtx::desligado(),
    );
    assert!(r.unwrap_err().to_string().contains("SHA-256"));
    assert!(!dirs.tools().join("ffmpeg").exists());
    assert!(tmp_vazio(&dirs));
}

#[test]
fn download_interrompido_nao_deixa_nada() {
    let t = Tmp::new("corte");
    let dirs = StudioDirs::from_root(t.0.clone());
    let zip = zip_com(&[("bin/ffmpeg", b"x", 0o755)]);
    let r = instalar(
        &dirs,
        &pacote(sha(&zip), "bin/ffmpeg"),
        &BaixadorFalso {
            dados: zip,
            falhar_no_meio: true,
        },
        &JobCtx::desligado(),
    );
    assert!(r.is_err());
    assert!(!dirs.tools().join("ffmpeg").exists());
    assert!(tmp_vazio(&dirs));
}

#[test]
fn zip_slip_recusado() {
    let t = Tmp::new("slip");
    let root = t.0.join("studio");
    std::fs::create_dir_all(&root).unwrap();
    let dirs = StudioDirs::from_root(root.clone());
    let zip = zip_com(&[
        ("../../fora.txt", b"mal", 0o644),
        ("bin/ffmpeg", b"x", 0o755),
    ]);
    let r = instalar(
        &dirs,
        &pacote(sha(&zip), "bin/ffmpeg"),
        &BaixadorFalso {
            dados: zip,
            falhar_no_meio: false,
        },
        &JobCtx::desligado(),
    );
    assert!(r.is_err());
    assert!(!t.0.join("fora.txt").exists());
    assert!(!dirs.tools().join("ffmpeg").exists());
    assert!(tmp_vazio(&dirs));
}

#[test]
fn versao_anterior_fica_se_a_nova_falhar() {
    let t = Tmp::new("antiga");
    let dirs = StudioDirs::from_root(t.0.clone());
    let antiga = dirs.tools().join("ffmpeg").join("bin");
    std::fs::create_dir_all(&antiga).unwrap();
    std::fs::write(antiga.join("ffmpeg"), b"antiga").unwrap();
    let zip = zip_com(&[("bin/ffmpeg", b"x", 0o755)]);
    let _ = instalar(
        &dirs,
        &pacote("11".repeat(32).leak(), "bin/ffmpeg"),
        &BaixadorFalso {
            dados: zip,
            falhar_no_meio: false,
        },
        &JobCtx::desligado(),
    );
    assert_eq!(std::fs::read(antiga.join("ffmpeg")).unwrap(), b"antiga");
}

#[test]
fn manifesto_valido() {
    let m = carregar_manifesto();
    for p in m {
        assert_eq!(p.sha256.len(), 64, "{p:?}");
        assert!(p.sha256.chars().all(|c| c.is_ascii_hexdigit()), "{p:?}");
        assert!(p.url.starts_with("https://"), "{p:?}");
    }
    for f in [Ferramenta::Source2Viewer, Ferramenta::Ffmpeg] {
        for plat in ["linux-x86_64", "windows-x86_64"] {
            assert!(
                m.iter().any(|p| p.ferramenta == f && p.plataforma == plat),
                "{f:?} {plat}"
            );
        }
    }
}

/// Baixa cada pacote do manifesto e confere o SHA-256. Só roda com `STUDIO_TESTE_REDE=1`.
#[test]
fn manifesto_hashes_conferem() {
    if std::env::var_os("STUDIO_TESTE_REDE").is_none() {
        eprintln!("sem STUDIO_TESTE_REDE: teste de rede pulado");
        return;
    }
    let t = Tmp::new("rede");
    let mut erros = Vec::new();
    for p in carregar_manifesto() {
        let arq = t.0.join("pacote");
        let mut f = std::fs::File::create(&arq).unwrap();
        BaixadorHttp
            .baixar(p.url, &mut f, &JobCtx::desligado())
            .unwrap();
        drop(f);
        let real = sha256_arquivo(&arq).unwrap();
        if real != p.sha256 {
            erros.push(format!("{}: manifesto {} / real {real}", p.url, p.sha256));
        }
    }
    assert!(erros.is_empty(), "{}", erros.join("\n"));
}

#[cfg(unix)]
#[test]
fn ferramenta_que_nao_responde_mantem_a_anterior() {
    let t = Tmp::new("muda");
    let dirs = StudioDirs::from_root(t.0.clone());
    let antiga = dirs.tools().join("ffmpeg").join("bin");
    std::fs::create_dir_all(&antiga).unwrap();
    std::fs::write(antiga.join("ffmpeg"), b"antiga").unwrap();
    // Executável novo que não imprime versão nenhuma (por exemplo, falta uma biblioteca).
    let zip = zip_com(&[("bin/ffmpeg", b"#!/bin/sh\nexit 1\n", 0o755)]);
    let r = instalar(
        &dirs,
        &pacote(sha(&zip), "bin/ffmpeg"),
        &BaixadorFalso {
            dados: zip,
            falhar_no_meio: false,
        },
        &JobCtx::desligado(),
    );
    assert!(r.is_err(), "{r:?}");
    assert_eq!(std::fs::read(antiga.join("ffmpeg")).unwrap(), b"antiga");
    assert!(tmp_vazio(&dirs));
}

#[cfg(unix)]
#[test]
fn executavel_sem_bit_de_execucao_no_zip_ainda_roda() {
    let t = Tmp::new("semx");
    let dirs = StudioDirs::from_root(t.0.clone());
    let zip = zip_com(&[(
        "bin/ffmpeg",
        b"#!/bin/sh\necho 'ffmpeg version 6.1.1'\n",
        0o644,
    )]);
    let info = instalar(
        &dirs,
        &pacote(sha(&zip), "bin/ffmpeg"),
        &BaixadorFalso {
            dados: zip,
            falhar_no_meio: false,
        },
        &JobCtx::desligado(),
    )
    .unwrap();
    assert_eq!(info.versao.as_deref(), Some("6.1.1"));
}
