# Studio — Marcos 1–3 (janela, ferramentas, assets) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Abrir o Studio numa janela com viewport wgpu, detectar/instalar as ferramentas
externas e navegar e importar assets do Deadlock (heróis, props, mapas) para o cache.

**Architecture:** Workspace cargo com crates `studio-core` (pastas e regras de segurança),
`studio-render` (wgpu, offscreen), `studio-tools` (detectar/instalar ferramentas),
`studio-assets` (Steam, origem do jogo, índice do VPK, importação) e `studio-app` (eframe
com backend wgpu). Trabalho lento roda em threads de fundo que reportam por canal
(`Job`) para a UI.

**Tech Stack:** Rust estável (edition 2021), eframe/egui com feature `wgpu`, wgpu, glam,
serde + ron + serde_json, ureq, sha2, zip, flate2, tar, xz2, crc32fast, rfd, anyhow,
thiserror, tempfile (dev). No Windows: winreg.

**Spec:** `docs/superpowers/specs/2026-12-14-studio-design.md`

## Global Constraints

- Projeto independente, código 100% próprio. Não abrir nem copiar código, scripts,
  shaders ou dados do SourceOpenFilm (spec §8.8).
- Sem arquivo LICENSE por enquanto (licença a definir pelo usuário).
- Linux e Windows 10/11. Caminhos sempre via `std::path`, nunca strings com `/`.
- Acesso ao jogo é só leitura. Nada é criado, alterado ou apagado em caminho que tenha
  um componente `steamapps` (comparação sem diferenciar maiúsculas).
- Tudo que o programa escreve fica dentro da raiz do Studio: `tools/`, `vpk_mirror/`,
  `cache/`, `config/`, `logs/`.
- Downloads de `tools/`: URL + SHA-256 fixos num manifesto; hash conferido antes de
  extrair. Blender é só detectado, nunca instalado.
- Origem do jogo: `install`, `clone` ou `auto` (auto = clone quando existe).
- Deadlock: appid `1422450`, VPK principal `game/citadel/pak01_dir.vpk` dentro da pasta
  do app (`steamapps/common/Deadlock`).
- Importação nunca trava a UI: sempre em thread de fundo com progresso e log.
- Interface em pt-BR; textos em `crates/studio-app/src/textos.rs`.

## Review Focus

1. Biblioteca da Steam em outro disco/pasta com espaço ou acento
   (`D:\Jogos Steam\SteamLibrary`) → o Deadlock é encontrado (teste na Task 5).
2. Deadlock não instalado ou `pak01_dir.vpk` ausente → o app abre, o navegador mostra
   "Deadlock não encontrado" e um botão para escolher a pasta; nada entra em pânico
   (testes nas Tasks 5 e 6, verificação manual na Task 9).
3. Download interrompido ou hash diferente → nada fica em `tools/<nome>/`, erro claro
   (teste na Task 4).
4. Espaço insuficiente para o clone de 60+ GB → recusado antes de copiar; arquivo
   parcial apagado se a cópia falhar ou for cancelada (testes na Task 6).
5. Link simbólico ou `..` dentro da raiz que aponta para `steamapps` → escrita recusada
   (teste na Task 1).

---

### Task 1: Workspace, pastas e guarda de escrita (`studio-core`)

**Files:**
- Create: `Cargo.toml` (workspace com `crates/*`, `resolver = "2"`)
- Create: `.gitignore` (`/target`, `/tools`, `/vpk_mirror`, `/cache`, `/config`, `/logs`)
- Create: `crates/studio-core/Cargo.toml`, `crates/studio-core/src/lib.rs`
- Create: `crates/studio-core/src/dirs.rs`, `crates/studio-core/src/guard.rs`
- Test: `crates/studio-core/tests/guard.rs`

**Interfaces:**
- Produces:
  - `pub struct StudioDirs { pub root: PathBuf }` com `fn tools(&self) -> PathBuf`,
    `vpk_mirror()`, `cache()`, `config()`, `logs()`; `fn from_root(root: PathBuf) -> Self`;
    `fn detect() -> Self` (variável `STUDIO_ROOT`, senão a pasta do executável).
  - `pub fn ensure_writable(dirs: &StudioDirs, path: &Path) -> Result<PathBuf, GuardError>`
    — devolve o caminho canonizado se estiver dentro de `dirs.root` e sem componente
    `steamapps`. Para caminho que ainda não existe, canoniza o ancestral existente mais
    próximo e junta o resto.
  - `pub enum GuardError { ForaDaRaiz(PathBuf), PastaDaSteam(PathBuf) }` (thiserror).
  - `pub struct Job` / `pub enum JobMsg { Progresso { feito: u64, total: u64 }, Log(String), Fim(Result<(), String>) }`
    e `pub fn spawn_job(nome: &str, f: impl FnOnce(&JobCtx) -> anyhow::Result<()> + Send + 'static) -> Job`;
    `JobCtx { fn progresso(&self, feito: u64, total: u64); fn log(&self, s: impl Into<String>); fn cancelado(&self) -> bool }`;
    `Job { fn recv_all(&self) -> Vec<JobMsg>; fn cancelar(&self); }`.

- [ ] **Step 1: Write the failing tests** em `tests/guard.rs`:
  - `aceita_dentro_da_raiz`: `ensure_writable(&dirs, &root.join("cache/x.glb"))` é `Ok`.
  - `recusa_fora_da_raiz`: `root/../outro` → `Err(GuardError::ForaDaRaiz(_))`.
  - `recusa_steamapps_mesmo_dentro_da_raiz`: `root/SteamApps/common/a` →
    `Err(GuardError::PastaDaSteam(_))`.
  - `recusa_symlink_para_steamapps` (só `#[cfg(unix)]`): criar `tmp/steamapps/common`,
    symlink `root/link -> tmp/steamapps/common`; `root/link/a.txt` → `PastaDaSteam`.
  - `job_reporta_e_termina`: job que chama `progresso(1,2)`, `log("oi")` e retorna Ok;
    após `join` simples por polling, as mensagens contêm `Progresso{1,2}`, `Log("oi")`,
    `Fim(Ok(()))` nessa ordem.
- [ ] **Step 2:** `cargo test -p studio-core` → FAIL (itens não definidos).
- [ ] **Step 3: Implement** `dirs.rs`, `guard.rs` e `job.rs` com as assinaturas acima.
  Job usa `std::thread` + `std::sync::mpsc` + `Arc<AtomicBool>` para cancelar.
- [ ] **Step 4:** `cargo test -p studio-core` → PASS.
- [ ] **Step 5: Commit** `git commit -m "core: pastas do Studio, guarda de escrita e jobs"`

### Task 2: Renderer offscreen com grade (`studio-render`)

**Files:**
- Create: `crates/studio-render/Cargo.toml`, `src/lib.rs`, `src/camera.rs`,
  `src/grid.rs`, `src/grid.wgsl`, `src/target.rs`
- Test: `crates/studio-render/tests/offscreen.rs`, testes unitários em `camera.rs`

**Interfaces:**
- Produces:
  - `pub struct OrbitCamera { pub alvo: Vec3, pub distancia: f32, pub yaw: f32, pub pitch: f32, pub fov_y: f32 }`
    com `fn view_proj(&self, aspect: f32) -> Mat4` (perspectiva reverse-Z, near 0.05),
    `fn orbitar(&mut self, dx: f32, dy: f32)` (pitch limitado a ±89°),
    `fn zoom(&mut self, passos: f32)` (distância limitada a [0.1, 10_000]),
    `fn pan(&mut self, dx: f32, dy: f32)`.
  - `pub struct RenderTarget { pub color: wgpu::Texture, pub view: wgpu::TextureView, pub depth: wgpu::TextureView, pub size: (u32, u32) }`
    com `fn new(device: &wgpu::Device, w: u32, h: u32) -> Self` (cor `Rgba8UnormSrgb`,
    profundidade `Depth32Float`).
  - `pub struct SceneRenderer` com `fn new(device: &wgpu::Device) -> Self` e
    `fn render(&self, device, queue, alvo: &RenderTarget, cam: &OrbitCamera)` — limpa
    para `#2B2D31`, desenha grade no plano XZ (linha a cada 1 m, eixo X vermelho, Z azul),
    fade por distância.
  - `pub fn read_pixels(device, queue, alvo: &RenderTarget) -> Vec<u8>` (RGBA, linhas
    sem padding).
- [ ] **Step 1: Write the failing tests**:
  - `camera.rs`: `pitch_limitado` (orbitar(0, 1000) → pitch ≤ 89°), `zoom_limitado`,
    `view_proj_ponto_alvo_no_centro` (alvo projetado cai em NDC (0,0) ± 1e-4).
  - `tests/offscreen.rs::grade_renderiza`: pede adaptador com
    `force_fallback_adapter: true`; se não houver adaptador, `eprintln!` e retorna
    (teste pula). Renderiza 64×64 com câmera padrão; o pixel do canto superior esquerdo
    é a cor de fundo (±2) e existe ao menos um pixel com vermelho > 150 e verde < 80
    (eixo X).
- [ ] **Step 2:** `cargo test -p studio-render` → FAIL.
- [ ] **Step 3: Implement** os tipos acima. Grade como triângulo de tela cheia que
  intersecta o raio com o plano y=0 no shader (sem buffer de vértices).
- [ ] **Step 4:** `cargo test -p studio-render` → PASS (ou "pulado" sem adaptador no CI
  sem GPU; instalar `mesa-vulkan-drivers` no CI Linux para lavapipe).
- [ ] **Step 5: Commit** `git commit -m "render: alvo offscreen, câmera orbital e grade"`

### Task 3: Janela com viewport (`studio-app`)

**Files:**
- Create: `crates/studio-app/Cargo.toml` (binário `studio`), `src/main.rs`,
  `src/app.rs`, `src/viewport.rs`, `src/textos.rs`

**Interfaces:**
- Consumes: `StudioDirs::detect`, `SceneRenderer`, `RenderTarget`, `OrbitCamera`.
- Produces: `pub struct StudioApp` (implementa `eframe::App`) com painéis: esquerda
  "Assets" (vazio por enquanto), centro viewport, embaixo "Tarefas" (lista de `Job`s
  com barra de progresso). `viewport.rs`: `pub struct Viewport { fn ui(&mut self, ui: &mut egui::Ui, rs: &egui_wgpu::RenderState) }`
  — renderiza no `RenderTarget` do tamanho do painel (recria ao redimensionar),
  registra a textura com `egui_wgpu::Renderer::register_native_texture` /
  `update_egui_texture_from_wgpu_texture` e mostra como `egui::Image`. Arrastar com botão
  esquerdo orbita, meio faz pan, roda dá zoom.
- [ ] **Step 1:** `cargo build -p studio-app` com `main.rs` abrindo
  `eframe::run_native("Studio", NativeOptions { renderer: eframe::Renderer::Wgpu, .. }, ..)`.
- [ ] **Step 2: Implement** `StudioApp` e `Viewport` como acima; textos fixos de
  `textos.rs` (`pub const PAINEL_ASSETS: &str = "Assets"; pub const PAINEL_TAREFAS: &str = "Tarefas";`).
- [ ] **Step 3: Verify (manual)** `cargo run -p studio-app` → janela abre, grade
  visível, orbitar/pan/zoom respondem, redimensionar não distorce.
- [ ] **Step 4: Commit** `git commit -m "app: janela eframe/wgpu com viewport e painéis"`

### Task 4: Ferramentas externas: detectar e instalar (`studio-tools`)

**Files:**
- Create: `crates/studio-tools/Cargo.toml`, `src/lib.rs`, `src/detect.rs`,
  `src/install.rs`, `src/manifest.rs`, `tools-manifest.toml`
- Test: `crates/studio-tools/tests/detect.rs`, `tests/install.rs`

**Interfaces:**
- Consumes: `StudioDirs`, `ensure_writable`, `JobCtx`.
- Produces:
  - `pub enum Ferramenta { Python, Source2Viewer, Ffmpeg, Blender }`
  - `pub struct ToolInfo { pub ferramenta: Ferramenta, pub exe: PathBuf, pub versao: Option<String>, pub origem: Origem }`,
    `pub enum Origem { Sistema, PastaTools }`.
  - `pub fn detectar(dirs: &StudioDirs, f: Ferramenta, path_env: Option<&OsStr>) -> Option<ToolInfo>`
    — ordem: `tools/<nome>/` primeiro para Source2Viewer/Ffmpeg/Python, depois PATH
    (`path_env`, `None` = variável real), depois caminhos conhecidos (Blender:
    `/usr/bin/blender`, `C:\Program Files\Blender Foundation\Blender *\blender.exe`).
    Python exige ≥ 3.10 (lê `--version`). Nomes de executável: `python3`/`python.exe`,
    `Source2Viewer-CLI`/`Source2Viewer-CLI.exe`, `ffmpeg`/`ffmpeg.exe`,
    `blender`/`blender.exe`.
  - `pub struct Pacote { pub ferramenta: Ferramenta, pub plataforma: String, pub url: String, pub sha256: String, pub formato: Formato, pub exe_relativo: PathBuf }`,
    `pub enum Formato { Zip, TarGz, TarXz }`; `pub fn carregar_manifesto() -> Vec<Pacote>`
    (de `include_str!("../tools-manifest.toml")`).
  - `pub fn instalar(dirs: &StudioDirs, p: &Pacote, baixar: &dyn Baixador, ctx: &JobCtx) -> anyhow::Result<ToolInfo>`
    e `pub trait Baixador { fn baixar(&self, url: &str, destino: &Path, ctx: &JobCtx) -> anyhow::Result<()>; }`
    com `pub struct BaixadorHttp` (ureq).
  - Fluxo de `instalar`: baixa em `tools/.tmp/<nome>.part` → confere SHA-256 → extrai em
    `tools/.tmp/<nome>/` → renomeia para `tools/<nome>/` (apaga versão antiga só depois).
    Qualquer erro apaga `tools/.tmp/<nome>*`. Toda escrita passa por `ensure_writable`.
- [ ] **Step 1: Write the failing tests**:
  - `detect.rs::acha_no_path`: pasta temp com executável falso `ffmpeg` (script que
    imprime `ffmpeg version 7.1`), `path_env = Some(tmp)` → `Some(ToolInfo { origem: Sistema, versao: Some("7.1"), .. })` (Unix; no Windows `.bat` equivalente).
  - `detect.rs::prefere_pasta_tools`: o mesmo em `root/tools/ffmpeg/` e no PATH → origem
    `PastaTools`.
  - `detect.rs::python_antigo_recusado`: falso `python3` que imprime `Python 3.8.10` → `None`.
  - `install.rs::instala_zip_com_hash_certo`: `BaixadorFalso` copia um zip gerado no teste;
    sha certo → `tools/ffmpeg/bin/ffmpeg` existe e `.tmp` vazio.
  - `install.rs::hash_errado_nao_deixa_nada`: sha errado → `Err`, `tools/ffmpeg` não
    existe, `tools/.tmp` vazio.
  - `install.rs::download_interrompido_nao_deixa_nada`: baixador grava metade e retorna
    `Err` → mesmo resultado.
  - `install.rs::manifesto_valido`: todo `Pacote` tem sha de 64 hex, URL `https://`, e
    existem pacotes `linux-x86_64` e `windows-x86_64` para Python, Source2Viewer e Ffmpeg.
- [ ] **Step 2:** `cargo test -p studio-tools` → FAIL.
- [ ] **Step 3: Implement** detecção e instalação. Preencher `tools-manifest.toml` com as
  versões estáveis atuais (Source2Viewer-CLI do release do ValveResourceFormat; ffmpeg
  estático; Python embeddable no Windows e python-build-standalone no Linux), baixando cada
  arquivo uma vez para calcular o SHA-256.
- [ ] **Step 4:** `cargo test -p studio-tools` → PASS.
- [ ] **Step 5: Commit** `git commit -m "tools: detecção e instalação com SHA-256"`

### Task 5: Encontrar o Deadlock na Steam (`studio-assets::steam`)

**Files:**
- Create: `crates/studio-assets/Cargo.toml`, `src/lib.rs`, `src/vdf.rs`, `src/steam.rs`
- Test: `crates/studio-assets/tests/steam.rs`, fixtures em `tests/fixtures/steam/`

**Interfaces:**
- Produces:
  - `pub fn parse_vdf(texto: &str) -> anyhow::Result<VdfNode>`;
    `pub enum VdfNode { Valor(String), Bloco(Vec<(String, VdfNode)>) }` com
    `fn get(&self, chave: &str) -> Option<&VdfNode>` (sem diferenciar maiúsculas) e
    `fn str(&self) -> Option<&str>`. Aceita aspas, escapes `\\` e `\"`, comentários `//`.
  - `pub const DEADLOCK_APPID: u32 = 1422450;`
  - `pub struct DeadlockInstall { pub pasta_app: PathBuf, pub vpk_principal: PathBuf, pub build_id: Option<u64> }`
  - `pub fn raizes_steam_padrao() -> Vec<PathBuf>` — Linux: `~/.steam/steam`,
    `~/.local/share/Steam`, `~/.var/app/com.valvesoftware.Steam/.local/share/Steam`;
    Windows: `HKCU\Software\Valve\Steam\SteamPath` (winreg) e
    `C:\Program Files (x86)\Steam`.
  - `pub fn encontrar_deadlock(raizes: &[PathBuf]) -> Option<DeadlockInstall>` — lê
    `<raiz>/steamapps/libraryfolders.vdf`, para cada biblioteca com o appid em `apps`
    lê `steamapps/appmanifest_1422450.acf` (`installdir`, `buildid`) e confere que
    `common/<installdir>/game/citadel/pak01_dir.vpk` existe.
  - `pub fn deadlock_em_pasta(pasta: &Path) -> Option<DeadlockInstall>` (pasta escolhida
    à mão: aceita a pasta do app ou a pasta `game/citadel`).
- [ ] **Step 1: Write the failing tests** (fixtures montadas em `tempdir`):
  - `vdf_basico` e `vdf_escapes` (caminho Windows `"D:\\Jogos Steam\\SteamLibrary"`).
  - `acha_em_segunda_biblioteca`: raiz sem o jogo, segunda biblioteca com espaço e acento
    no nome contendo o app → `Some`, `build_id == Some(21233442)`.
  - `sem_vpk_retorna_none`: manifesto existe mas `pak01_dir.vpk` não → `None`.
  - `sem_steam_retorna_none`: raízes inexistentes → `None`, sem pânico.
  - `pasta_manual_aceita_citadel`: `deadlock_em_pasta(.../game/citadel)` → `Some`.
- [ ] **Step 2:** `cargo test -p studio-assets --test steam` → FAIL.
- [ ] **Step 3: Implement** `vdf.rs` e `steam.rs`.
- [ ] **Step 4:** `cargo test -p studio-assets --test steam` → PASS.
- [ ] **Step 5: Commit** `git commit -m "assets: localizar o Deadlock na Steam"`

### Task 6: Origem do jogo e clone opcional (`studio-assets::origem`)

**Files:**
- Create: `crates/studio-assets/src/origem.rs`, `src/config.rs`
- Test: `crates/studio-assets/tests/origem.rs`

**Interfaces:**
- Consumes: `StudioDirs`, `ensure_writable`, `JobCtx`, `DeadlockInstall`.
- Produces:
  - `pub enum ModoOrigem { Install, Clone, Auto }` (serde, padrão `Auto`).
  - `pub struct ConfigStudio { pub modo_origem: ModoOrigem, pub pasta_deadlock: Option<PathBuf> }`
    salvo em `config/studio.ron`; `fn carregar(dirs) -> Self` (padrão se não existir ou
    inválido), `fn salvar(&self, dirs) -> anyhow::Result<()>`.
  - `pub fn vpk_em_uso(dirs: &StudioDirs, inst: &DeadlockInstall, modo: ModoOrigem) -> PathBuf`
    — `Install` → `inst.vpk_principal`; `Clone` → `vpk_mirror/pak01_dir.vpk`; `Auto` →
    o clone se `vpk_mirror/pak01_dir.vpk` existe, senão a instalação.
  - `pub fn clonar(dirs: &StudioDirs, inst: &DeadlockInstall, espaco_livre: &dyn Fn(&Path) -> u64, ctx: &JobCtx) -> anyhow::Result<()>`
    — copia todos os `*.vpk` de `game/citadel/` para `vpk_mirror/` (progresso em bytes),
    pula arquivo já presente com mesmo tamanho, recusa antes de copiar se faltar espaço
    (necessário = soma dos que faltam + 1 GiB), copia para `.part` e renomeia, apaga o
    `.part` em erro ou cancelamento, grava `vpk_mirror/build.txt` com o build id. Só lê a
    origem (abre com `File::open`).
  - `pub fn clone_desatualizado(dirs: &StudioDirs, inst: &DeadlockInstall) -> bool`.
- [ ] **Step 1: Write the failing tests**:
  - `auto_usa_instalacao_sem_clone` e `auto_usa_clone_quando_existe`.
  - `clona_e_pula_existentes`: 3 VPKs falsos, um já copiado → só 2 copiados (conferir
    pelo log/progresso), conteúdo igual, `build.txt` correto.
  - `recusa_sem_espaco`: `espaco_livre` retorna 10 bytes → `Err`, `vpk_mirror` sem arquivos.
  - `cancelamento_apaga_parcial`: `ctx.cancelado()` vira true no meio → nenhum `.part`
    sobrando.
  - `origem_intacta`: hash dos arquivos da origem antes == depois.
  - `desatualizado_quando_build_muda`.
  - `config_invalida_usa_padrao`: `studio.ron` com lixo → `ModoOrigem::Auto`.
- [ ] **Step 2:** `cargo test -p studio-assets --test origem` → FAIL.
- [ ] **Step 3: Implement** `origem.rs` e `config.rs`. Espaço livre real: `fs2::available_space`
  (adicionar `fs2`).
- [ ] **Step 4:** `cargo test -p studio-assets --test origem` → PASS.
- [ ] **Step 5: Commit** `git commit -m "assets: origem install/clone/auto e clone do VPK"`

### Task 7: Índice do VPK e categorias (`studio-assets::vpk`, `::indice`)

**Files:**
- Create: `crates/studio-assets/src/vpk.rs`, `src/indice.rs`
- Test: `crates/studio-assets/tests/vpk.rs` (gera VPK v2 sintético no teste)

**Interfaces:**
- Produces:
  - `pub struct EntradaVpk { pub caminho: String, pub crc: u32, pub tamanho: u32, pub arquivo: u16 }`
    (`caminho` em minúsculas com `/`, ex.: `models/heroes_staging/haze/haze.vmdl_c`).
  - `pub fn ler_diretorio_vpk(caminho: &Path) -> anyhow::Result<Vec<EntradaVpk>>` —
    formato VPK v1/v2: assinatura `0x55AA1234`; árvore extensão → pasta → nome
    (strings terminadas em 0, lista vazia fecha o nível; pasta `" "` = raiz); por entrada
    `crc u32, preload u16, arquivo u16, offset u32, tamanho u32, terminador 0xFFFF`,
    pular `preload` bytes; `tamanho` = preload + tamanho. Erro claro se a assinatura não
    bater.
  - `pub enum Categoria { Heroi, Prop, Mapa, Outro }` e
    `pub fn categorizar(caminho: &str) -> Categoria` — `.vmdl_c` sob `models/heroes` →
    Heroi; outro `.vmdl_c` sob `models/` → Prop; `maps/*.vpk` → Mapa; resto → Outro.
  - `pub struct Indice { pub build_id: Option<u64>, pub entradas: Vec<EntradaVpk> }` com
    `fn por_categoria(&self, c: Categoria) -> impl Iterator<Item=&EntradaVpk>`,
    `fn buscar(&self, texto: &str) -> Vec<&EntradaVpk>` (sem diferenciar maiúsculas) e
    `pub fn indice_cacheado(dirs, vpk: &Path, build_id: Option<u64>) -> anyhow::Result<Indice>`
    — salva em `cache/indice-<build_id ou "sem-build">.ron`; reaproveita se existir.
- [ ] **Step 1: Write the failing tests**:
  - `le_vpk_sintetico`: VPK com 3 arquivos (um na raiz, um com preload de 4 bytes) →
    3 entradas com caminhos, crc e tamanhos certos.
  - `assinatura_invalida_da_erro`.
  - `categorias`: tabela de caminhos → categoria esperada.
  - `indice_reaproveita_cache`: segunda chamada não lê o VPK (apagar o VPK entre as
    chamadas e ainda funcionar).
- [ ] **Step 2:** `cargo test -p studio-assets --test vpk` → FAIL.
- [ ] **Step 3: Implement** `vpk.rs` e `indice.rs`.
- [ ] **Step 4:** `cargo test -p studio-assets --test vpk` → PASS.
- [ ] **Step 5: Commit** `git commit -m "assets: leitor do diretório VPK e índice por categoria"`

### Task 8: Importar asset pelo Source2Viewer-CLI (`studio-assets::importar`)

**Files:**
- Create: `crates/studio-assets/src/importar.rs`
- Test: `crates/studio-assets/tests/importar.rs` (CLI falso)

**Interfaces:**
- Consumes: `ToolInfo` (Source2Viewer), `StudioDirs`, `ensure_writable`, `JobCtx`.
- Produces:
  - `pub fn pasta_cache(dirs: &StudioDirs, caminho_vpk: &str, build_id: Option<u64>) -> PathBuf`
    — `cache/assets/<16 hex de sha256(caminho + build)>/`.
  - `pub fn importar(dirs, s2v: &ToolInfo, vpk: &Path, caminho: &str, build_id: Option<u64>, ctx: &JobCtx) -> anyhow::Result<PathBuf>`
    — se a pasta de cache já tem `pronto.txt`, devolve o `.glb` sem chamar o CLI. Senão
    roda o CLI com saída em `<pasta>.tmp/`, repassa stdout/stderr linha a linha para
    `ctx.log`, falha se o código de saída ≠ 0 ou se nenhum `.glb` foi gerado, renomeia
    para a pasta final, grava `pronto.txt`, devolve o caminho do `.glb`.
  - `pub fn argumentos_s2v(vpk: &Path, caminho: &str, saida: &Path) -> Vec<OsString>` —
    conferir os parâmetros com `Source2Viewer-CLI --help` da versão do manifesto (entrada
    VPK, filtro pelo caminho do arquivo, pasta de saída, exportar glTF como GLB com
    materiais e animações) e fixá-los aqui com um comentário citando a versão.
- [ ] **Step 1: Write the failing tests** (CLI falso = script que grava os argumentos
  em `args.txt` e cria `<saida>/model.glb`; variante que sai com código 1):
  - `importa_e_cacheia`: primeira chamada cria `pronto.txt` e devolve `.glb`; segunda não
    chama o CLI (o script falso conta chamadas num arquivo).
  - `falha_do_cli_nao_deixa_cache`: código 1 → `Err` com a última linha do stderr; nem a
    pasta final nem `.tmp` existem.
  - `build_diferente_muda_pasta`.
- [ ] **Step 2:** `cargo test -p studio-assets --test importar` → FAIL.
- [ ] **Step 3: Implement** `importar.rs`.
- [ ] **Step 4:** `cargo test -p studio-assets --test importar` → PASS.
- [ ] **Step 5: Commit** `git commit -m "assets: importação pelo Source2Viewer-CLI com cache"`

### Task 9: Navegador de assets e tela de Ferramentas na UI

**Files:**
- Create: `crates/studio-app/src/navegador.rs`, `src/ferramentas_ui.rs`
- Modify: `crates/studio-app/src/app.rs`, `src/textos.rs`

**Interfaces:**
- Consumes: tudo das Tasks 1–8.
- Produces:
  - Navegador (painel esquerdo): estado "Deadlock não encontrado" com botão
    "Escolher pasta…" (rfd) → `deadlock_em_pasta`, salva em `ConfigStudio`; quando
    encontrado, abas Heróis / Props / Mapas / Outros, campo de busca, lista virtualizada
    (`ScrollArea::show_rows`). Duplo clique → `spawn_job("Importar …", importar)`; ao
    terminar, mostra o caminho do `.glb` na aba Tarefas (desenhar o modelo é do marco 4).
    Aviso "O jogo foi atualizado" quando `clone_desatualizado`.
  - Tela Ferramentas (menu "Ferramentas"): uma linha por `Ferramenta` com estado,
    versão, caminho, origem e botão "Instalar" (exceto Blender: "Não encontrado —
    instale o Blender 4.x ou 5.x"); seletor de origem Install / Clone / Auto e botão
    "Clonar VPKs…" com tamanho estimado.
  - Primeira execução: se Source2Viewer ou ffmpeg faltam, abre a tela Ferramentas.
- [ ] **Step 1: Implement** `navegador.rs` e `ferramentas_ui.rs` e ligar em `app.rs`.
  O índice é carregado num `Job` ao abrir (UI mostra "Indexando…").
- [ ] **Step 2:** `cargo clippy --workspace -- -D warnings` e `cargo test --workspace` → sem
  avisos, PASS.
- [ ] **Step 3: Verify (manual, com o Deadlock instalado)**:
  1. `STUDIO_ROOT=$(mktemp -d) cargo run -p studio-app` → tela Ferramentas abre; instalar
     Source2Viewer e ffmpeg → estados verdes.
  2. Navegador lista heróis; buscar "haze" filtra; duplo clique importa e a aba Tarefas
     mostra progresso e o caminho do `.glb`; segundo duplo clique é instantâneo (cache).
  3. Renomear temporariamente a pasta da Steam → app abre com "Deadlock não encontrado"
     sem pânico.
  4. `find "<pasta do Deadlock>" -newer <arquivo criado antes do teste>` → nada.
- [ ] **Step 4: Commit** `git commit -m "app: navegador de assets e tela de ferramentas"`

### Task 10: CI Linux e Windows

**Files:**
- Create: `.github/workflows/ci.yml`

- [ ] **Step 1:** Workflow com matriz `ubuntu-latest` e `windows-latest`: checkout,
  toolchain estável, cache do cargo, no Ubuntu `sudo apt-get install -y mesa-vulkan-drivers
  libgtk-3-dev`, depois `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`,
  `cargo test --workspace`.
- [ ] **Step 2: Verify** push numa branch → os dois jobs verdes.
- [ ] **Step 3: Commit** `git commit -m "ci: testes em Linux e Windows"`
