#![cfg(unix)]
mod common;
use common::Tmp;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use studio_core::StudioDirs;
use studio_tools::{detectar, extrair_versao, Ferramenta, Origem};

fn exe_falso(pasta: &Path, nome: &str, saida: &str) {
    std::fs::create_dir_all(pasta).unwrap();
    let p = pasta.join(nome);
    std::fs::write(&p, format!("#!/bin/sh\necho '{saida}'\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn acha_no_path() {
    let t = Tmp::new("path");
    let bin = t.0.join("bin");
    exe_falso(&bin, "ffmpeg", "ffmpeg version 7.1 Copyright (c) 2000-2024");
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let info = detectar(&dirs, Ferramenta::Ffmpeg, Some(bin.as_os_str())).unwrap();
    assert_eq!(info.origem, Origem::Sistema);
    assert_eq!(info.versao.as_deref(), Some("7.1"));
    assert_eq!(info.exe, bin.join("ffmpeg"));
}

#[test]
fn prefere_pasta_tools() {
    let t = Tmp::new("tools");
    let bin = t.0.join("bin");
    exe_falso(&bin, "ffmpeg", "ffmpeg version 7.1");
    let root = t.0.join("studio");
    exe_falso(
        &root.join("tools").join("ffmpeg").join("bin"),
        "ffmpeg",
        "ffmpeg version 7.0.2",
    );
    let dirs = StudioDirs::from_root(root.clone());
    let info = detectar(&dirs, Ferramenta::Ffmpeg, Some(bin.as_os_str())).unwrap();
    assert_eq!(info.origem, Origem::PastaTools);
    assert_eq!(info.versao.as_deref(), Some("7.0.2"));
}

#[test]
fn python_antigo_recusado() {
    let t = Tmp::new("py");
    let bin = t.0.join("bin");
    exe_falso(&bin, "python3", "Python 3.8.10");
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    assert!(detectar(&dirs, Ferramenta::Python, Some(bin.as_os_str())).is_none());
}

#[test]
fn python_novo_aceito() {
    let t = Tmp::new("py2");
    let bin = t.0.join("bin");
    exe_falso(&bin, "python3", "Python 3.12.3");
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let info = detectar(&dirs, Ferramenta::Python, Some(bin.as_os_str())).unwrap();
    assert_eq!(info.versao.as_deref(), Some("3.12.3"));
}

#[test]
fn ausente_retorna_none() {
    let t = Tmp::new("vazio");
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    assert!(detectar(&dirs, Ferramenta::Source2Viewer, Some(t.0.as_os_str())).is_none());
}

#[test]
fn versoes() {
    assert_eq!(
        extrair_versao("Blender 4.2.1 LTS").as_deref(),
        Some("4.2.1")
    );
    assert_eq!(
        extrair_versao("Source2Viewer-CLI 13.0.0+abcdef").as_deref(),
        Some("13.0.0")
    );
    assert_eq!(extrair_versao("sem versão aqui"), None);
}

#[test]
fn executavel_ocupado_por_instante_ainda_e_detectado() {
    // Enquanto alguém ainda tem o arquivo aberto para escrita, o exec falha com
    // ETXTBSY ("text file busy"). A detecção deve tentar de novo em vez de desistir.
    let t = Tmp::new("busy");
    let bin = t.0.join("bin");
    exe_falso(&bin, "python3", "Python 3.12.3");
    let aberto = std::fs::OpenOptions::new()
        .append(true)
        .open(bin.join("python3"))
        .unwrap();
    let solta = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(150));
        drop(aberto);
    });
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let info = detectar(&dirs, Ferramenta::Python, Some(bin.as_os_str()));
    solta.join().unwrap();
    assert_eq!(info.and_then(|i| i.versao).as_deref(), Some("3.12.3"));
}
