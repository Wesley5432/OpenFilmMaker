mod common;
use common::Tmp;
use std::time::{Duration, Instant};
use studio_core::{ensure_writable, spawn_job, GuardError, JobMsg, StudioDirs};

#[test]
fn aceita_dentro_da_raiz() {
    let t = Tmp::new("dentro");
    let dirs = StudioDirs::from_root(t.0.clone());
    let p = ensure_writable(&dirs, &t.0.join("cache").join("x.glb")).unwrap();
    assert_eq!(p, t.0.join("cache").join("x.glb"));
}

#[test]
fn recusa_fora_da_raiz() {
    let t = Tmp::new("fora");
    let root = t.0.join("studio");
    std::fs::create_dir_all(&root).unwrap();
    let dirs = StudioDirs::from_root(root.clone());
    let r = ensure_writable(&dirs, &root.join("..").join("outro"));
    assert!(matches!(r, Err(GuardError::ForaDaRaiz(_))), "{r:?}");
}

#[test]
fn recusa_steamapps_mesmo_dentro_da_raiz() {
    let t = Tmp::new("steam");
    let dirs = StudioDirs::from_root(t.0.clone());
    let r = ensure_writable(&dirs, &t.0.join("SteamApps").join("common").join("a"));
    assert!(matches!(r, Err(GuardError::PastaDaSteam(_))), "{r:?}");
}

#[cfg(unix)]
#[test]
fn recusa_symlink_para_steamapps() {
    let t = Tmp::new("link");
    let alvo = t.0.join("steamapps").join("common");
    std::fs::create_dir_all(&alvo).unwrap();
    let root = t.0.join("studio");
    std::fs::create_dir_all(&root).unwrap();
    std::os::unix::fs::symlink(&alvo, root.join("link")).unwrap();
    let dirs = StudioDirs::from_root(root.clone());
    let r = ensure_writable(&dirs, &root.join("link").join("a.txt"));
    assert!(matches!(r, Err(GuardError::PastaDaSteam(_))), "{r:?}");
}

#[test]
fn pastas_do_studio() {
    let dirs = StudioDirs::from_root("/r".into());
    assert_eq!(dirs.tools(), std::path::Path::new("/r/tools"));
    assert_eq!(dirs.vpk_mirror(), std::path::Path::new("/r/vpk_mirror"));
    assert_eq!(dirs.cache(), std::path::Path::new("/r/cache"));
    assert_eq!(dirs.config(), std::path::Path::new("/r/config"));
    assert_eq!(dirs.logs(), std::path::Path::new("/r/logs"));
}

#[test]
fn job_reporta_e_termina() {
    let job = spawn_job("teste", |ctx| {
        ctx.progresso(1, 2);
        ctx.log("oi");
        Ok(())
    });
    let mut msgs = Vec::new();
    let inicio = Instant::now();
    while !msgs.iter().any(|m| matches!(m, JobMsg::Fim(_))) {
        assert!(
            inicio.elapsed() < Duration::from_secs(5),
            "job não terminou"
        );
        msgs.extend(job.recv_all());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        msgs,
        vec![
            JobMsg::Progresso { feito: 1, total: 2 },
            JobMsg::Log("oi".into()),
            JobMsg::Fim(Ok(())),
        ]
    );
}

#[test]
fn job_cancelado_ve_flag() {
    let job = spawn_job("cancelar", |ctx| {
        let inicio = Instant::now();
        while !ctx.cancelado() {
            if inicio.elapsed() > Duration::from_secs(5) {
                return Err("nunca cancelado".into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Err("cancelado".into())
    });
    job.cancelar();
    let inicio = Instant::now();
    loop {
        let msgs = job.recv_all();
        if let Some(JobMsg::Fim(r)) = msgs.into_iter().last() {
            assert_eq!(r, Err("cancelado".to_string()));
            break;
        }
        assert!(inicio.elapsed() < Duration::from_secs(6));
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(unix)]
#[test]
fn recusa_parent_depois_de_inexistente_e_symlink() {
    let t = Tmp::new("bypass");
    let alvo = t.0.join("steamapps").join("common");
    std::fs::create_dir_all(&alvo).unwrap();
    let root = t.0.join("studio");
    std::fs::create_dir_all(&root).unwrap();
    std::os::unix::fs::symlink(&alvo, root.join("link")).unwrap();
    let dirs = StudioDirs::from_root(root.clone());
    let r = ensure_writable(
        &dirs,
        &root.join("nao_existe").join("..").join("link").join("x"),
    );
    assert!(matches!(r, Err(GuardError::PastaDaSteam(_))), "{r:?}");
}

#[cfg(unix)]
#[test]
fn criar_arquivo_novo_nao_segue_symlink_existente() {
    let t = Tmp::new("criar");
    let jogo = t.0.join("steamapps").join("jogo.vpk");
    std::fs::create_dir_all(jogo.parent().unwrap()).unwrap();
    std::fs::write(&jogo, b"original").unwrap();
    let root = t.0.join("studio");
    std::fs::create_dir_all(&root).unwrap();
    std::os::unix::fs::symlink(&jogo, root.join("a.part")).unwrap();
    let dirs = StudioDirs::from_root(root.clone());
    use std::io::Write;
    let mut f = studio_core::criar_arquivo_novo(&dirs, &root.join("a.part")).unwrap();
    f.write_all(b"novo").unwrap();
    assert_eq!(std::fs::read(&jogo).unwrap(), b"original");
    assert_eq!(std::fs::read(root.join("a.part")).unwrap(), b"novo");
}
