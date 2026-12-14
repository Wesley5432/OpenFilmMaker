#![cfg(unix)]
mod common;
use common::Tmp;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use studio_assets::{argumentos_s2v, importar, pasta_cache};
use studio_core::{JobCtx, StudioDirs};
use studio_tools::{Ferramenta, Origem, ToolInfo};

/// CLI falso: grava os argumentos, conta chamadas e cria o arquivo de `-o`.
fn cli_falso(pasta: &Path, falhar: bool) -> ToolInfo {
    std::fs::create_dir_all(pasta).unwrap();
    let exe = pasta.join("Source2Viewer-CLI");
    let corpo = if falhar {
        "echo 'carregando' ; echo 'Erro: recurso não encontrado' >&2 ; exit 1".to_string()
    } else {
        "saida=''; ant=''; for a in \"$@\"; do [ \"$ant\" = '-o' ] && saida=\"$a\"; ant=\"$a\"; done; \
         mkdir -p \"$(dirname \"$saida\")\"; echo glb > \"$saida\"; echo 'exportado'"
            .to_string()
    };
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"{d}/args.txt\"\necho x >> \"{d}/chamadas.txt\"\n{corpo}\n",
        d = pasta.display()
    );
    std::fs::write(&exe, script).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    ToolInfo {
        ferramenta: Ferramenta::Source2Viewer,
        exe,
        versao: None,
        origem: Origem::Sistema,
    }
}

fn chamadas(pasta: &Path) -> usize {
    std::fs::read_to_string(pasta.join("chamadas.txt"))
        .map(|s| s.lines().count())
        .unwrap_or(0)
}

const HAZE: &str = "models/heroes_staging/haze/haze.vmdl_c";

#[test]
fn importa_e_cacheia() {
    let t = Tmp::new("imp");
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let cli = t.0.join("cli");
    let s2v = cli_falso(&cli, false);
    let vpk = t.0.join("pak01_dir.vpk");
    let ctx = JobCtx::desligado();
    let glb = importar(&dirs, &s2v, &vpk, HAZE, Some(9), &ctx).unwrap();
    assert!(glb.is_file());
    assert_eq!(glb.extension().unwrap(), "glb");
    assert!(glb.starts_with(pasta_cache(&dirs, HAZE, Some(9))));
    assert!(pasta_cache(&dirs, HAZE, Some(9))
        .join("pronto.txt")
        .is_file());
    let args = std::fs::read_to_string(cli.join("args.txt")).unwrap();
    assert!(args.lines().any(|l| l == HAZE), "{args}");
    let glb2 = importar(&dirs, &s2v, &vpk, HAZE, Some(9), &ctx).unwrap();
    assert_eq!(glb, glb2);
    assert_eq!(chamadas(&cli), 1, "segunda importação deve vir do cache");
}

#[test]
fn falha_do_cli_nao_deixa_cache() {
    let t = Tmp::new("impfalha");
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let s2v = cli_falso(&t.0.join("cli"), true);
    let erro = importar(
        &dirs,
        &s2v,
        &t.0.join("x.vpk"),
        HAZE,
        Some(9),
        &JobCtx::desligado(),
    )
    .unwrap_err()
    .to_string();
    assert!(erro.contains("recurso não encontrado"), "{erro}");
    let final_ = pasta_cache(&dirs, HAZE, Some(9));
    assert!(!final_.exists());
    let tmp: PathBuf = format!("{}.tmp", final_.display()).into();
    assert!(!tmp.exists());
}

#[test]
fn build_diferente_muda_pasta() {
    let t = Tmp::new("impbuild");
    let dirs = StudioDirs::from_root(t.0.clone());
    assert_ne!(
        pasta_cache(&dirs, HAZE, Some(1)),
        pasta_cache(&dirs, HAZE, Some(2))
    );
    assert_ne!(
        pasta_cache(&dirs, HAZE, Some(1)),
        pasta_cache(&dirs, "outro.vmdl_c", Some(1))
    );
    assert_eq!(
        pasta_cache(&dirs, HAZE, None),
        pasta_cache(&dirs, HAZE, None)
    );
}

#[test]
fn argumentos_do_cli() {
    let a: Vec<String> = argumentos_s2v(
        Path::new("/j/pak01_dir.vpk"),
        HAZE,
        Path::new("/s/haze.glb"),
    )
    .into_iter()
    .map(|s| s.to_string_lossy().into_owned())
    .collect();
    let junto = a.join(" ");
    assert!(junto.contains("-i /j/pak01_dir.vpk"), "{junto}");
    assert!(junto.contains(&format!("-f {HAZE}")), "{junto}");
    assert!(junto.contains("-o /s/haze.glb"), "{junto}");
    assert!(junto.contains("--gltf_export_format glb"), "{junto}");
    assert!(a.contains(&"--gltf_export_materials".to_string()));
    assert!(a.contains(&"--gltf_export_animations".to_string()));
}

fn cli_script(pasta: &Path, corpo: &str) -> ToolInfo {
    std::fs::create_dir_all(pasta).unwrap();
    let exe = pasta.join("Source2Viewer-CLI");
    std::fs::write(&exe, format!("#!/bin/sh\n{corpo}\n")).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    ToolInfo {
        ferramenta: Ferramenta::Source2Viewer,
        exe,
        versao: None,
        origem: Origem::Sistema,
    }
}

#[test]
fn saida_nao_utf8_nao_derruba_importacao() {
    let t = Tmp::new("utf8");
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let s2v = cli_script(
        &t.0.join("cli"),
        "printf 'Jo\\343o\\n'; printf 'Jo\\343o\\n' >&2; i=0; while [ $i -lt 20000 ]; do echo linha$i; i=$((i+1)); done; \
         saida=''; ant=''; for a in \"$@\"; do [ \"$ant\" = '-o' ] && saida=\"$a\"; ant=\"$a\"; done; echo glb > \"$saida\"",
    );
    let r = importar(
        &dirs,
        &s2v,
        &t.0.join("x.vpk"),
        HAZE,
        Some(1),
        &JobCtx::desligado(),
    );
    assert!(r.is_ok(), "{r:?}");
}

#[test]
fn importacao_cancelavel() {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    let t = Tmp::new("cancelimp");
    let dirs = StudioDirs::from_root(t.0.join("studio"));
    let s2v = cli_script(&t.0.join("cli"), "echo comecou; sleep 30");
    let (ctx, _rx) = JobCtx::com_cancelamento(Arc::new(AtomicBool::new(true)));
    let inicio = std::time::Instant::now();
    let r = importar(&dirs, &s2v, &t.0.join("x.vpk"), HAZE, Some(1), &ctx);
    assert!(r.is_err());
    assert!(
        inicio.elapsed() < std::time::Duration::from_secs(10),
        "{:?}",
        inicio.elapsed()
    );
    let final_ = pasta_cache(&dirs, HAZE, Some(1));
    assert!(!PathBuf::from(format!("{}.tmp", final_.display())).exists());
}
