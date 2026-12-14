# Workshop SFM → Source 2 + Interface Modernizada — Plano de Implementação

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Modernizar a interface do Studio (tema escuro, navegação lateral, painéis recolhíveis, thumbnails) e implementar o fluxo Workshop que converte rig do Source Filmmaker original (Source 1) para GLB Source 2 verificado, empacotável estilo workshop SFM.

**Architecture:** Duas frentes sobre a base existente. Interface: novo `tema.rs` + layout com navegação lateral em `app.rs`, reutilizando o sistema de tarefas (`Tarefas`/`JobCtx`). Conversão: novo crate de lógica em `studio-assets` (`conversao.rs` detecta o modelo SFM e orquestra Source2Viewer-CLI + conversor DMX via `studio-tools`; `pacote.rs` empacota), com verificação do rig lendo o GLB final antes de aceitar.

**Tech Stack:** Rust 2021 (workspace), eframe/egui 0.38, wgpu 30, Source2Viewer-CLI (externo, SHA-256), serde_json para leitura mínima do GLB.

**Spec:** `docs/superpowers/specs/2026-12-14-workshop-sfm-source2-design.md`

## Global Constraints

- Textos de UI em pt-BR, centralizados em `crates/studio-app/src/textos.rs`; nomes públicos novos seguem o padrão pt-BR do projeto (`carregar_manifesto`, `instalar_ferramenta`).
- Toda ferramenta externa nova entra pelo manifesto de `studio-tools` com SHA-256 conferido antes de extrair (padrão de `install.rs`/`manifest.rs`); download via `Baixador`/`BaixadorHttp`, hash via `sha256_arquivo`.
- Conversões, thumbnails e indexações rodam como tarefas de fundo (`Tarefas::iniciar`/`iniciar_unica` + `JobCtx` com progresso/log/cancelar); nunca bloquear a thread da UI.
- Arquivos gerados só dentro das pastas do `StudioDirs` (`cache/`, `tools/`), via `ensure_writable`/`criar_arquivo_novo` quando aplicável.
- Testes: `cargo test` roda na máquina do usuário (o sandbox não tem toolchain Rust); cada tarefa termina com teste nomeado e commit próprio.

## Review Focus

- **Pasta SFM inválida ou incompleta** (sem `.mdl`, sem materiais): erro claro em pt-BR, nenhuma tarefa pendurada nem pacote parcial. → Task 4 (`detectar_modelo_sfm`).
- **GLB "convertido" sem rig** (DMX falhou silenciosamente: sem `skins`, sem ossos ou sem pesos): relatório reprova e o resultado não vira pacote. → Task 4 (`verificar_rig`).
- **GLB/thumbnail grande travando a UI**: leitura e geração só em tarefa de fundo, com cancelamento respeitado. → Tasks 3 e 6.
- **SHA-256 do novo pacote DMX errado no manifesto**: instalação falha antes de extrair; nunca executa binário não conferido. → Task 1.
- **Cancelar a conversão no meio**: arquivos temporários limpos, nenhum `workshop/<nome>/` parcial aceito. → Tasks 4–5.

---

### Task 1: Pacote do conversor DMX no manifesto (`studio-tools`)

**Files:**
- Modify: `crates/studio-tools/src/manifest.rs`
- Test: `crates/studio-tools/tests/install.rs` (teste de rede existente `manifesto_hashes_conferem` cobre o pacote novo)

**Interfaces:**
- Consumes: `PACOTES`, `Pacote { ferramenta, plataforma, versao, url, sha256, formato, exe_relativo }`, `Ferramenta` (adicionar variante se o conversor não for uma das quatro atuais — preferir variante nova `ConversorDmx` a reutilizar uma errada).
- Produces: pacote instalável via `pacote_para(Ferramenta::ConversorDmx)` + `instalar_ferramenta`.

- [ ] **Step 1: Spike — confirmar a ferramenta DMX.** Baixe manualmente o candidato (conversor DMX→glTF/animação compatível com o pipeline), rode sobre um `.dmx` de sample do SFM e confirme que a saída é consumível (JSON/GLB com canais de animação). Se falhar, troque o candidato antes de seguir; registre a escolha e o comando exato no topo do `manifest.rs`.
- [ ] **Step 2: Adicionar a entrada ao manifesto** com `plataforma` da máquina atual (`plataforma_atual()`), URL oficial e SHA-256 real do arquivo baixado no spike.
- [ ] **Step 3: Verificar.** `cargo test -p studio-tools` na máquina do usuário; com `STUDIO_TESTE_REDE=1`, `manifesto_hashes_conferem` deve incluir o pacote novo e passar.
- [ ] **Step 4: Commit.** `git add crates/studio-tools/src/manifest.rs && git commit -m "tools: pacote do conversor DMX no manifesto"`

### Task 2: Tema escuro + navegação lateral (`studio-app`)

**Files:**
- Create: `crates/studio-app/src/tema.rs`
- Modify: `crates/studio-app/src/app.rs`, `crates/studio-app/src/main.rs`, `crates/studio-app/src/textos.rs` (acento/rótulos da navegação lateral)

**Interfaces:**
- Consumes: `eframe::App::ui` atual (painéis top/bottom/left/central), `Tela::{Cena, Ferramentas}`.
- Produces: `tema::aplicar(ctx: &egui::Context)`; enum `Tela` ganha variante `Workshop` (a tela em si chega na Task 6 — até lá, mostra placeholder com texto de `textos.rs`); `mod tema;` declarado no `main.rs`.

- [ ] **Step 1: Escrever `tema.rs`** com `aplicar()` configurando `ctx.set_style`/`Visuals::dark()` customizados (cores de painel/fundo/seleção, espaçamento `item_spacing`/`button_padding`, cantos) e estilo de texto base. Sem lógica nova.
- [ ] **Step 2: Trocar a barra superior por navegação lateral** em `app.rs`: `egui::Panel::left("navegacao")` com `selectable_value` para Cena/Workshop/Ferramentas reusando os textos existentes + novos em `textos.rs`; painel de assets e de tarefas viram recolhíveis (`Panel::... .collapsible(true)` onde o egui 0.38 suportar, senão botão manual de mostrar/ocultar com `bool` em `StudioApp`).
- [ ] **Step 3: Ligar o tema** no `new()` via `cc.egui_ctx` (chamar `tema::aplicar(&cc.egui_ctx)` antes de montar o app).
- [ ] **Step 4: Verificar** manualmente: `cargo run -p studio-app` — Cena e Ferramentas funcionam como antes, tarefas continuam aparecendo/canceláveis, primeira execução sem ferramentas essenciais ainda abre em Ferramentas.
- [ ] **Step 5: Commit.** `git add crates/studio-app && git commit -m "app: tema escuro e navegação lateral"`

### Task 3: Thumbnails de assets com cache em disco (`studio-app`)

**Files:**
- Modify: `crates/studio-app/src/navegador.rs`
- Test: lógica pura testável em `crates/studio-assets/tests/` apenas se a chave do cache virar função no assets; a UI é verificada manualmente

**Interfaces:**
- Consumes: `Navegador { jogo, indice }`, `importar()`/`pasta_cache()` de `studio-assets`, `Tarefas::iniciar_unica` com chave `thumb:<caminho_vpk>`.
- Produces: `fn caminho_thumbnail(dirs: &StudioDirs, glb: &Path) -> PathBuf` (em `navegador.rs` ou `studio-assets` se precisar de teste) e grade/lista no painel de assets usando a imagem quando existir, inicial do nome quando não.

- [ ] **Step 1: Definir a chave do thumbnail** (hash estável do caminho do GLB, mesmo estilo FNV-1a de `pasta_cache`) guardada em `cache/thumbs/<hex>.png`.
- [ ] **Step 2: Gerar em tarefa de fundo**: ao importar/mostrar um asset cujo GLB existe mas o thumb não, disparar `iniciar_unica("thumb:…")` que renderiza via `studio-render` (alvo offscreen pequeno) ou, na falta do render da malha, grava placeholder; nunca na thread da UI.
- [ ] **Step 3: Exibir** no painel de assets: imagem (`ui.image`) com tamanho fixo quando o arquivo existir; senão, caixa com a inicial do nome do asset. Busca e duplo clique atuais preservados.
- [ ] **Step 4: Verificar** manualmente com o Deadlock instalado: importar um herói, fechar/reabrir, thumbnail persiste vindo do cache.
- [ ] **Step 5: Commit.** `git add crates/studio-app/src/navegador.rs && git commit -m "app: thumbnails de assets com cache em disco"`

### Task 4: Conversão SFM → GLB com verificação do rig (`studio-assets`)

**Files:**
- Create: `crates/studio-assets/src/conversao.rs`
- Modify: `crates/studio-assets/src/lib.rs` (declarar `mod conversao;` + reexports)
- Test: `crates/studio-assets/tests/conversao.rs`

**Interfaces:**
- Consumes: `argumentos_s2v(vpk, caminho, saida)`, `importar()` (mesmo regime de erros), `ToolInfo`/`Ferramenta` de `studio-tools`, `JobCtx`.
- Produces:
  - `pub struct ModeloSfm { pub pasta: PathBuf, pub mdl: PathBuf, pub dmxs: Vec<PathBuf> }`
  - `pub fn detectar_modelo_sfm(pasta: &Path) -> Result<ModeloSfm, String>`
  - `pub struct RelatorioRig { pub ossos: usize, pub tem_skin: bool, pub tem_pesos: bool, pub animacoes: usize, pub valido: bool }`
  - `pub fn verificar_rig(glb: &Path) -> Result<RelatorioRig, String>`
  - `pub fn converter_sfm(dirs: &StudioDirs, modelo: &ModeloSfm, ctx: &JobCtx) -> Result<PathBuf, String>` (devolve o `.glb` final em `cache/convertidos/<hex>/`)

- [ ] **Step 1: Teste que falha — pasta inválida.**
```rust
#[test]
fn pasta_sem_mdl_eh_erro_claro() {
    let t = ...; // tmpdir vazio, mesmo padrão de tests/common
    let e = detectar_modelo_sfm(&t).unwrap_err();
    assert!(e.contains("modelo"), "{e}");
}
```
- [ ] **Step 2: Rodar e confirmar a falha** (`cargo test -p studio-assets conversao` → erro de compilação/função inexistente, na máquina do usuário).
- [ ] **Step 3: Implementar `detectar_modelo_sfm`**: procura o primeiro `.mdl` na pasta (e subpastas imediatas), coleta `.dmx` vizinhos; sem `.mdl` → `Err` com o texto do passo 1. Respeitar `ensure_writable` apenas na escrita posterior, nunca na leitura.
- [ ] **Step 4: Teste que falha — GLB sem skin é reprovado.** Monte um GLB mínimo em bytes (header `glTF` + chunk JSON sem `skins`) num helper do teste e afirme `verificar_rig(...).valido == false`; e um GLB com `skins`/`animations` sintéticos → `valido == true`, `ossos > 0`.
- [ ] **Step 5: Implementar `verificar_rig`** lendo só o chunk JSON do GLB (`serde_json`): `valido = tem_skin && ossos > 0 && tem_pesos`; `tem_pesos` = ao menos um accessor de `JOINTS_0`/`WEIGHTS_0` presente nas primitivas. GLB truncado/sem chunk JSON → `Err`.
- [ ] **Step 6: Implementar `converter_sfm`** orquestrando: (a) export do modelo via `argumentos_s2v` para pasta temporária sob `cache/`; (b) se `modelo.dmxs` não estiver vazia, rodar o conversor da Task 1 sobre cada `.dmx`; (c) `verificar_rig` no GLB final — reprovado → `Err` com o relatório no texto; aprovado → move para `cache/convertidos/<hex>/` e devolve o caminho. `ctx.cancelado()` checado entre etapas; em cancelamento ou erro, pasta temporária é removida e nada fica em `convertidos/`.
- [ ] **Step 7: Verificar** `cargo test -p studio-assets conversao` verde + teste manual com sample real do spike da Task 1.
- [ ] **Step 8: Commit.** `git add crates/studio-assets && git commit -m "assets: conversão SFM para GLB com verificação do rig"`

### Task 5: Empacotamento estilo workshop (`studio-assets`)

**Files:**
- Create: `crates/studio-assets/src/pacote.rs`
- Modify: `crates/studio-assets/src/lib.rs`
- Test: `crates/studio-assets/tests/pacote.rs`

**Interfaces:**
- Consumes: GLB aprovado pela Task 4 (`PathBuf`), `StudioDirs::cache()`.
- Produces:
  - `pub fn empacotar_workshop(dirs: &StudioDirs, nome: &str, glb: &Path) -> Result<PathBuf, String>` → cria `cache/workshop/<nome>/` com o GLB, texturas irmãs encontradas ao lado do GLB, e `manifesto.txt` (`nome=`, `origem=sfm`, `convertido_em=`, linhas `arquivo=` por item).

- [ ] **Step 1: Teste que falha** — empacotar GLB sintético num `StudioDirs` tmp gera a pasta, o `manifesto.txt` contém `nome=`/`origem=sfm` e a lista de arquivos inclui o GLB.
- [ ] **Step 2: Implementar** `empacotar_workshop` (cópia, não move; falha no meio remove a pasta parcial) e exportar em `lib.rs`.
- [ ] **Step 3: Verificar** `cargo test -p studio-assets pacote` verde.
- [ ] **Step 4: Commit.** `git add crates/studio-assets && git commit -m "assets: empacotamento workshop com manifesto"`

### Task 6: Tela Workshop + viewport com a malha (`studio-app` / `studio-render`)

**Files:**
- Create: `crates/studio-app/src/workshop_ui.rs`
- Modify: `crates/studio-app/src/app.rs` (variante `Tela::Workshop` real), `crates/studio-app/src/viewport.rs`, `crates/studio-app/src/textos.rs`, `crates/studio-render/src/lib.rs` (+ novo `malha.rs` se o carregador couber)

**Interfaces:**
- Consumes: `detectar_modelo_sfm`, `converter_sfm`, `empacotar_workshop`, `RelatorioRig` (Task 4/5); `Tarefas::iniciar_unica` com chave `workshop:convert:<pasta>`; resultado via `Resultado<PathBuf>`/`Resultado<RelatorioRig>`.
- Produces: tela Workshop funcional; `studio_render::carregar_malha(glb: &Path) -> Result<Malha, String>` consumido pelo `viewport.rs` para desenhar a malha convertida/importada quando selecionada (estática primeiro; skinning/animação no viewport é extensão explícita se sobrar fôlego — o aceite é o rig verificado + malha visível).

- [ ] **Step 1: Carregador mínimo de malha no `studio-render`** (`malha.rs`): lê `POSITION`/`NORMAL`/`indices` do GLB via JSON+binário e expõe buffers wgpu; teste unitário com GLB sintético de 1 triângulo (contagem de vértices/índices), sem GPU.
- [ ] **Step 2: `workshop_ui.rs`**: campo de pasta (colar caminho, mesmo padrão de `ESCOLHER_PASTA` do navegador), botão "Converter" → tarefa única que roda `detectar_modelo_sfm` + `converter_sfm`; ao terminar, mostra o `RelatorioRig` (ossos/animações/válido) e habilita "Empacotar" (`empacotar_workshop`) e "Ver na Cena" (guarda o GLB no estado do app e troca para `Tela::Cena`).
- [ ] **Step 3: Viewport** desenha a malha carregada sobre a grade quando houver seleção; sem seleção, comportamento atual intacto.
- [ ] **Step 4: Verificar** de ponta a ponta com um modelo SFM real: converter → relatório válido → ver na Cena → empacotar → `cache/workshop/<nome>/manifesto.txt` confere. Pasta inválida mostra o erro da Task 4 sem travar.
- [ ] **Step 5: Commit.** `git add crates/studio-app crates/studio-render && git commit -m "app: tela Workshop SFM→Source 2 com viewport de malha"`
