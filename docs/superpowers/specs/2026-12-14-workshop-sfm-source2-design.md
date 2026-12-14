# Workshop SFM → Source 2 + Interface Modernizada — Desenho

**Data:** 2026-12-14
**Status:** aprovado pelo usuário em conversa
**Base:** `main` @ `e5db32b` (após unificação das branches e correção de exports do `studio-tools`)

## Intenção

Duas frentes, em ordem de entrega: (1) modernizar a interface do `studio-app` (egui 0.38, tema escuro, navegação lateral, painéis recolhíveis) para comportar o novo fluxo; (2) implementar um **workshop de conversão de rig do Source Filmmaker original (Source 1) para Source 2**, inspirado no Workshop do SFM clássico, de forma que o usuário escolha um modelo do SFM na máquina dele, converta o rig (malha, esqueleto, pesos de skinning, animações) e veja o resultado no viewport do Studio — e, numa etapa final, empacote no formato de pasta estilo workshop para uso em ferramentas Source 2.

## Estado atual (verificado no código)

- `studio-assets` já importa recursos do VPK do Deadlock via Source2Viewer-CLI para GLB com materiais e animações (`importar.rs`, `--gltf_export_animations`, `--gltf_textures_adapt`), com cache por hash FNV-1a do caminho + build id.
- Detecção do Deadlock via Steam já existe (`steam.rs`: `encontrar_deadlock`, `raizes_steam_padrao`, `deadlock_em_pasta`, `DEADLOCK_APPID`); origem install/clone/auto configurável (`origem.rs`, `config.rs`).
- `studio-tools` instala Python/Source2Viewer-CLI/ffmpeg com SHA-256 conferido (`install.rs`, `manifest.rs`); Blender só é detectado.
- `studio-app` é egui básico: barra superior (Cena/Ferramentas), painel de assets à esquerda, painel de tarefas inferior, viewport wgpu com grade + câmera orbital no centro. Sem tema customizado, sem thumbnails, sem tela de workshop.
- `studio-render` desenha apenas grade + câmera; não carrega malhas GLB ainda.

## Objetivos

1. Interface modernizada: tema escuro consistente, navegação lateral por ícones/texto, painéis recolhíveis, grade de assets com thumbnails, tela Ferramentas com status claro, tela **Workshop** nova.
2. Conversor de rig SFM (Source 1) → GLB com skin/animações, usando o pipeline via glTF intermediário (Abordagem A), com **verificação do rig** (ossos, pesos, animações) antes de aceitar o resultado.
3. Empacotamento final estilo workshop (pasta + manifesto) sobre o GLB produzido.

## Não-objetivos

- Conversor nativo em Rust de `.mdl`/DMX (Abordagem B) — evolução futura se o glTF intermediário não bastar.
- Publicação na Steam Workshop via API/conta de publisher — fora de escopo; o "workshop" aqui é o fluxo local de converter/empacotar, compatível em espírito com o SFM original.
- Compilação Valve oficial para `.vmdl` binário dentro do escopo inicial; o entregável inicial é o GLB verificado + pacote. A etapa `.vmdl` fica como extensão documentada.

## Abordagens consideradas

- **A — pipeline via glTF intermediário (escolhida):** ler a pasta do modelo SFM (`.mdl` + materiais + `.dmx`), exportar com ferramentas externas baixadas com SHA-256 (Source2Viewer-CLI para o modelo; conversor DMX→animações), montar GLB com skin/esqueleto/animações, verificar o rig, mostrar no viewport e empacotar. Reaproveita o que já funciona; elo frágil é o DMX→animações.
- **B — conversor nativo Rust:** parser MDL/DMX próprio e gerador `.vmdl`. Controle total, mas é projeto grande (formatos por versão do MDL S1 + DMX). Adiada.
- **C — só empacotamento workshop:** estrutura de pasta/manifesto sem converter rig. Rápida, mas não resolve a conversão; entra como etapa final sobre a A.

## Desenho

### Interface modernizada (`studio-app`)

- Tema: `eframe`/`egui` dark com accent único, espaçamentos densos mas legíveis, painéis com cantos e separadores sutis; textos continuam centralizados em `textos.rs` (pt-BR).
- Layout: barra lateral esquerda de navegação (Cena, Assets, Workshop, Ferramentas) substituindo a barra superior; painel de assets recolhível; painel de tarefas inferior recolhível com progresso por tarefa.
- Assets: grade/lista com thumbnails geradas a partir do GLB importado (ou placeholder com inicial quando não houver render), busca já existente preservada, duplo clique continua importando.
- Workshop: tela nova com (a) escolha da pasta do modelo SFM/DMX na máquina, (b) botão converter → tarefa de fundo com progresso/log/cancelar (reaproveitando `Tarefas`/`JobCtx`), (c) resumo da verificação do rig, (d) botão empacotar.
- Viewport: continua wgpu offscreen; passa a receber a malha do GLB convertido/importado quando houver (carregamento de malha é trabalho do `studio-render`, ver plano).

### Conversor SFM → Source 2 (`studio-assets` novo módulo `conversao.rs` + `studio-tools`)

- Entrada: pasta de um modelo SFM (`.mdl` compilado ou fonte DMX + referências), detectada por extensão; validação amigável com erro claro em pt-BR quando a pasta não é um modelo válido.
- Etapa 1 — malha/rig: invocar Source2Viewer-CLI (já gerenciado por `studio-tools`) exportando GLB com skin e animações, reusando `argumentos_s2v` onde aplicável.
- Etapa 2 — animações DMX: quando o modelo trouxer `.dmx`, converter as animações para o GLB (ferramenta externa gerenciada em `studio-tools`, com SHA-256 no manifesto, seguindo o padrão de `install.rs`/`manifest.rs`).
- Etapa 3 — verificação do rig: ler o GLB resultante e conferir presença de skin, número de ossos > 0, pesos por vértice presentes e pelo menos uma animação quando a origem declara ter; resultado vira um relatório (`RelatorioRig`) mostrado na tela Workshop. GLB reprovado não é aceito como convertido.
- Etapa 4 — empacotamento: gerar pasta `workshop/<nome>/` com o GLB, texturas e um `manifesto.txt` simples (nome, origem SFM, data, ferramenta), no espírito do workshop do SFM original.

### Ferramentas (`studio-tools`)

- Novo pacote no manifesto para o conversor DMX escolhido (plataforma atual, SHA-256 conferido pelo `manifesto_hashes_conferem` quando `STUDIO_TESTE_REDE=1`), reusando `instalar`/`Baixador`/`sha256_arquivo` já corrigidos.

## Arquivos

- Criar: `crates/studio-app/src/tema.rs`, `crates/studio-app/src/workshop_ui.rs`, `crates/studio-assets/src/conversao.rs`, `crates/studio-assets/src/pacote.rs` (empacotamento)
- Modificar: `crates/studio-app/src/app.rs` (layout/navegação), `textos.rs` (novos textos), `viewport.rs` (malha quando disponível), `navegador.rs` (thumbnails), `crates/studio-assets/src/lib.rs` (exports), `crates/studio-tools/src/manifest.rs` (novo pacote), `crates/studio-render/src/lib.rs` (carregador de malha GLB mínimo, se o plano confirmar a dependência)

## Riscos e decisões do implementador

- O conversor DMX concreto (qual ferramenta externa) deve ser confirmado no início da execução com um spike de 1 tarefa: exportar um sample real e conferir skin/animações; se falhar, registrar e ajustar a etapa 2 antes de construir a UI sobre ela.
- Geração de thumbnail a partir do GLB pode ser cara no primeiro acesso; é tarefa de fundo com cache em disco, nunca na thread da UI.
- Nomes públicos novos devem manter o padrão pt-BR do projeto (`carregar_manifesto`, `instalar_ferramenta`, `texto_build` etc.).

## Critérios de aceite

- App abre com tema/layout novo sem regressão (Cena/Ferramentas continuam funcionando, tarefas continuam canceláveis).
- Dado um modelo SFM real de sample, o fluxo Workshop converte, o relatório confirma rig válido, e o viewport mostra a malha; pasta de pacote gerada contém GLB + manifesto.
- Pasta inválida produz erro claro e nenhuma tarefa pendurada.
- `cargo test` verde nos crates tocados (rodado na máquina do usuário; sandbox não tem toolchain Rust).
