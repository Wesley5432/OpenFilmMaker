# Studio — design (2026-12-14)

Um "Source Filmmaker" novo, focado no Deadlock, escrito em Rust. O programa em Rust é a
cabeça do projeto: tem viewport, timeline e render próprios. As outras ferramentas
(Source2Viewer-CLI, Python, Blender, ffmpeg) ficam por trás, chamadas pelo programa.

O Studio é um **projeto independente, escrito do zero**. Referências de ideias e de
fluxo de trabalho: o **Source Filmmaker original** e o **SourceOpenFilm**
(github.com/TheVixcho/SourceOpenFilm, GPL-3.0). Nenhum código, script, shader ou dado do
SourceOpenFilm é copiado ou portado (seção 8.8). Licença: escolha do usuário, a definir.

Identidade própria: o jeito de trabalhar vem do **Source Filmmaker original** (Filme →
Shots, Clip Editor, Motion Editor, Graph Editor, Animation Set Editor), mantendo o legado
da animação do SFM ao lado de um modo avançado por keyframes. O SourceOpenFilm serve de
referência do que já é possível com o Deadlock. Diferenciais próprios na seção 8.10.

## 1. Intenção

- Fazer vídeos e imagens com heróis, mapas e animações do Deadlock com mais conforto e
  qualidade que o SFM original.
- Tudo em um programa só: achar o asset, montar a cena, animar, renderizar e exportar.
- Rodar em Linux e Windows 10/11.

## 2. Objetivos

1. Encontrar o Deadlock sozinho (Steam nativo, Flatpak, Windows) e listar heróis, skins,
   animações e mapas.
2. Importar modelos, esqueletos, animações e texturas pelo Source2Viewer-CLI, com cache.
3. Viewport 3D própria em **wgpu** com skinning na GPU, iluminação e sombras.
4. Editor de animação: clipes por personagem, pose manual por osso (FK), câmera com
   keyframes, luzes com keyframes, timeline com curvas.
5. Render offline em qualquer resolução e taxa de quadros, independente do tempo real.
6. Exportar MP4 / WebM / MOV / sequência de JPG via ffmpeg.
7. Opcional: gerar `.blend` e renderizar com Cycles (RT) via Blender headless.
8. Na primeira execução, instalar Python, Source2Viewer-CLI e ffmpeg em `tools/` quando
   não estiverem disponíveis no sistema.

## 3. Não-objetivos (v1)

- Lip sync, rig facial e partículas `.vpcf` na v1. Entram depois (marco 12).
- Pintura de textura, grading completo, empacotar mod `.vpk`, auto-updater.
- Física, ragdoll, simulação de tecido.
- Edição de malha ou de textura.
- Outros jogos Source 2 (a arquitetura não deve impedir, mas não é alvo).
- Bevy, Unity ou outro motor pronto. O motor é próprio (wgpu + egui), por decisão do usuário.

## 4. Anti-objetivos (falha mesmo que "funcione")

- Escrever qualquer coisa dentro da pasta do Deadlock/Steam. Acesso ao jogo é só leitura.
- Distribuir assets da Valve junto com o programa ou dentro de projetos compartilhados.
  Cada usuário extrai do próprio jogo.
- Copiar ou portar qualquer código, script, shader, dado de rig ou animação do
  SourceOpenFilm (ou de outro projeto GPL). Tudo é escrito do zero.
- O vídeo exportado diferir da timeline (quadros pulados, tempo derivado do relógio real).
- Viewport que trava a interface enquanto importa (importação sempre em segundo plano).

## 5. Restrições

- Projeto independente, código 100% próprio. Licença a definir pelo usuário.
- Rust estável (cargo). No Windows, MSVC C++ Build Tools.
- Gráficos via **wgpu** (Vulkan no Linux; DX12 ou Vulkan no Windows). UI via **egui**.
- As ferramentas externas e seus papéis vêm da tabela do usuário:

| Ferramenta | Papel | Linux | Windows |
|---|---|---|---|
| Rust (cargo) | compilar `studio/` | rustup | rustup + MSVC Build Tools |
| Python 3 | extração de VPK, scripts do Blender e de render | instalado em `tools/python/` ou o python3 do sistema | instalado em `tools\python\` ou Python 3.10+ do sistema |
| Source2Viewer-CLI | descompilar `.vpk` → `.glb/.gltf` (só leitura) | `tools/source2viewer/` | `tools\source2viewer\` |
| Blender 4.x/5.x | opcional: gerar `.blend`, Cycles RT | `/usr/bin/blender` ou PATH | `blender.exe` detectado ou PATH |
| ffmpeg | exportar MP4/WebM/MOV/JPG | `tools/ffmpeg/` ou PATH | `tools\ffmpeg\` ou PATH |
| Deadlock (Steam) | leitura dos VPKs direto da instalação ou de um clone opcional em `vpk_mirror/` (60+ GB) | Steam nativo ou Flatpak | Steam (`C:\Program Files (x86)\Steam\...`) |

## 6. Abordagens consideradas

1. **Bevy + egui**: glTF, skinning, animação e PBR já prontos. Mais rápido até o primeiro
   vídeo, mas preso às decisões e às quebras de versão do Bevy.
2. **wgpu + egui, motor próprio** ← **escolhida pelo usuário.** Controle total do renderer,
   do formato de cena e do pipeline de export. Custo: escrever skinning, reprodução de
   animação, sombras e o carregador de glTF.
3. **Vulkan puro (ash)**: ainda mais trabalho que a 2 e sem ganho no Windows.

## 7. Arquitetura

Workspace cargo em `studio/`:

```
studio/
  Cargo.toml                (workspace)
  crates/
    studio-app/             binário: janela (winit), egui, painéis, viewport
    studio-core/            cena, timeline, keyframes, curvas, undo/redo, salvar/abrir
    studio-assets/          achar o jogo, índice do VPK, mirror, cache, chamar S2V-CLI, ler glTF
    studio-render/          renderer wgpu: skinning, materiais, sombras, offscreen
    studio-anim/            avaliar clipes + poses + mistura → matrizes dos ossos
    studio-tools/           detectar/instalar Python, S2V-CLI, ffmpeg; localizar Blender
    studio-export/          laço de render offline, envio de quadros ao ffmpeg, ponte Blender
  python/
    vpk_extract.py          extração/listagem auxiliar de VPK
    blender_build_scene.py  monta a cena no Blender a partir do JSON + GLBs
    blender_render.py       render Cycles, quadros em PNG
  tools/                    (criado pelo programa, fora do git)
  vpk_mirror/               (criado pelo programa, fora do git)
  cache/                    (GLBs e texturas convertidos, fora do git)
```

Dependência entre crates: `app → {core, assets, render, anim, tools, export}`;
`export → {core, render, anim, tools}`; `render` e `anim` não conhecem a UI.

### 7.1 Fluxo de dados

```
Deadlock VPKs ──(clone único, só leitura)──► vpk_mirror/
   │
   ├─ índice (lista de arquivos) ─► navegador de assets
   └─ Source2Viewer-CLI ─► cache/<hash>/model.glb + texturas
                              │
                      studio-assets (gltf) ─► Mesh, Skeleton, Clip, Material
                              │
         studio-core (Cena) ──┼── studio-anim (pose no tempo t)
                              │
                       studio-render (wgpu)
                         │                 │
                  viewport (egui)    offscreen N×M ─► ffmpeg (stdin) ─► MP4/WebM/MOV/JPG
                                           │
                               (opcional) JSON + GLBs ─► Blender -b ─► Cycles ─► ffmpeg
```

## 8. Partes

### 8.1 studio-tools (primeira execução)

- Para cada ferramenta: procurar primeiro no PATH ou nos caminhos conhecidos, depois em
  `tools/`. Se não achar, oferecer instalação.
- Instalação: baixar uma versão fixa (URL + SHA-256 num manifesto dentro do programa),
  conferir o hash, extrair em `tools/<nome>/`. Nunca instalar no sistema.
- O Blender só é detectado, nunca instalado. Sem Blender, as funções Cycles e `.blend`
  ficam desativadas, com um aviso.
- Uma tela de "Ferramentas" mostra versão, caminho e estado de cada uma.

### 8.2 studio-assets

- **Achar o jogo**: ler `libraryfolders.vdf` da Steam:
  - Linux: `~/.steam/steam`, `~/.local/share/Steam`,
    `~/.var/app/com.valvesoftware.Steam/.local/share/Steam` (Flatpak).
  - Windows: registro `HKCU\Software\Valve\Steam\SteamPath` e o caminho padrão.
  Achar o app do Deadlock e a pasta `game/citadel/`. Permitir escolher a pasta à mão.
- **Origem do jogo**: `install` (lê os VPKs na
  pasta da Steam, só leitura), `clone` (cópia em `vpk_mirror/`) ou `auto` (o clone quando
  existe). Escolhida em um lugar só. O clone checa espaço em disco antes, mostra progresso
  e guarda o build id da Steam para avisar quando o jogo atualizou.
- **Mapas** (marco 11): importar o mapa pelo Source2Viewer-CLI com lightmaps, skybox,
  luzes e névoa, por um pipeline próprio, e desenhar com essas luzes pré-calculadas. Carregar por partes e descartar o que está fora
  da câmera.
- **Índice**: lista de arquivos do VPK (caminho, tamanho, CRC) salva em disco. O navegador
  agrupa por tipo: heróis, skins, animações, mapas, props.
- **Importar**: chamar o Source2Viewer-CLI para o recurso pedido, saída em
  `cache/<hash do caminho + build>/`. Sempre em tarefa de fundo, com progresso e log.
- **Carregar glTF** (crate `gltf`): malhas, esqueleto (hierarquia, bind pose, matrizes
  inversas), clipes de animação, materiais e texturas → tipos internos do Studio.
- Converter eixos e escala do Source 2 para o sistema do Studio num único lugar.

### 8.3 studio-anim

- Avaliar um clipe no tempo t (interpolação linear de posição/escala, slerp de rotação,
  respeitando a interpolação do glTF).
- Camadas por personagem: clipe base (com recorte, velocidade e loop) → poses manuais por
  osso (FK, keyframes) somadas por cima → pose final.
- Mistura entre dois clipes com peso animável (transição).
- Saída: matrizes dos ossos para o renderer.
- Função pura `pose(cena, t)` sem estado escondido: o mesmo `t` dá sempre a mesma pose.

### 8.4 studio-core

- **Filme → Shots** (como o SFM): o projeto é um filme com uma lista de shots. Cada shot
  tem duração, câmera ativa, cenário, atores, props e luzes próprios. Áudio no nível do
  filme.
- **Controles**: cada ator expõe uma lista de controles animáveis (ossos, e depois rosto e
  olhos). Cada controle guarda curvas por canal (posição, rotação, escala ou valor).
- **Curvas**: keyframes com interpolação constante, linear ou bezier, alças editáveis.
  Uma representação única serve aos dois modos de animação (seção 8.9).
- **Camadas**: animação do jogo (clipe) → camadas de animação do usuário, cada uma com
  peso e liga/desliga.
- **Timeline**: em quadros, fps do filme (padrão 30).
- **Undo/redo**: toda edição passa por comandos reversíveis.
- **Arquivo**: `*.studio.ron` (texto, versionável no git). Referencia assets pelo caminho
  dentro do VPK, nunca embute o asset. Campo de versão do formato desde o início.
- Autosave periódico em arquivo separado.

### 8.5 studio-render (wgpu)

- Skinning na GPU (compute ou vertex shader), até 4 influências por vértice.
- Material dos heróis: shader estilizado próprio, em WGSL, que imita o visual do Deadlock
  a partir das texturas exportadas, com equivalente em nodes do Blender para o render
  Cycles ficar parecido. Mais um modo PBR simples.
- Mapas: lightmaps, skybox e névoa.
- Luzes: direcional, pontual e spot; mapa de sombra para a direcional; luz ambiente
  (cor ou HDRI).
- MSAA na viewport; no export, MSAA mais alto e supersampling opcional.
- Pós: tonemapping, exposição, profundidade de campo da câmera (v1 simples).
- Render offscreen em qualquer resolução, separado do tamanho da janela.
- Gizmos (mover, girar) e grade desenhados por cima, sem aparecer no export.

### 8.6 studio-app (UI)

- Painéis: navegador de assets, viewport, hierarquia da cena, propriedades, timeline com
  editor de curvas, log de tarefas.
- Selecionar osso clicando no modelo ou na hierarquia; girar com gizmo.
- Câmera de trabalho livre e "olhar pela câmera da cena".
- Tocar a timeline em tempo real (pode pular quadros na prévia; o export nunca pula).
- Idioma da interface: português (pt-BR), textos num arquivo separado para traduzir depois.

### 8.7 studio-export

- Laço offline: para cada quadro → `pose(cena, t)` → render offscreen → ler os pixels →
  escrever no stdin do ffmpeg (RGBA bruto). Áudio da cena passado ao ffmpeg junto.
- Predefinições: MP4 (H.264, `-preset veryfast` por padrão, CRF ajustável), WebM (VP9),
  MOV (ProRes), sequência de JPG/PNG.
- Cancelar a qualquer momento; mostrar quadro atual, tempo restante.
- **Ponte Blender (opcional)**: gravar `scene.json` (personagens, poses por quadro ou
  clipes, câmeras, luzes) + caminhos dos GLBs; rodar
  `blender -b -P python/blender_build_scene.py -- scene.json` para gerar `.blend`, ou
  `blender_render.py` para render Cycles em PNG e depois ffmpeg.

### 8.8 SourceOpenFilm: só referência

- Pode: estudar recursos, telas e fluxo do SourceOpenFilm para decidir o que o Studio
  deve ter; usar a documentação pública do Source2Viewer-CLI, do glTF e do Deadlock.
- Não pode: copiar ou traduzir código, scripts Python, shaders, dados de rig ou as
  animações padrão dele. Quem implementa uma parte não abre o código equivalente do
  SourceOpenFilm.
- Os scripts Python do Studio (extração e Blender) são escritos do zero.
- Importar arquivos do SourceOpenFilm (`.sofanim.json`) fica para depois e só por
  compatibilidade de formato, lendo o JSON, sem usar código dele.

### 8.9 Estrutura e animação herdadas do SFM

**Clip Editor**: monta o filme. Os shots ficam em sequência numa trilha; dá para cortar,
reordenar, mudar a duração e escolher a câmera de cada shot. Faixas de áudio embaixo.

**Animation Set Editor**: painel com os atores do shot e a lista de controles de cada um
(agrupados: corpo, mãos, rosto, olhos), com sliders. Presets procedurais aplicados à
seleção: *Zero*, *Padrão* (bind pose), *Suavizar*, *Ruído*, *Copiar/colar pose*.

**Câmera de trabalho × câmera do shot**: navegar livre na viewport sem mexer no
enquadramento do shot. Atalho para alternar e para "colocar a câmera do shot aqui".

Dois modos de animação, sobre as mesmas curvas:

1. **Modo Clássico (legado do SFM, "Motion Editor")**
   - **Seleção de tempo com falloff**: quatro marcadores definem a faixa (subida, trecho
     cheio, descida). Mexer num slider ou num gizmo aplica a mudança com peso 100% no
     trecho cheio e peso suavizado nas rampas. Interpolação da rampa: linear, suave
     (ease) ou constante.
   - **Gravação ao vivo**: com a timeline tocando, mexer num controle grava keyframes.
   - **Presets procedurais** respeitando a seleção de tempo e o falloff.
   - As edições escrevem keyframes nas curvas (um por quadro na faixa afetada). Um comando
     *Simplificar* reduz keyframes dentro de uma tolerância.

2. **Modo Avançado (keyframes, "Graph Editor" + "Dope Sheet")**
   - Editor de curvas: várias curvas juntas, alças bezier, tipos de tangente (auto, plana,
     linear, constante, quebrada), encaixe em quadros, normalizar visualização.
   - Dope Sheet: keyframes por controle em linhas; mover, escalar no tempo, copiar e colar.
   - Filtro de Euler para rotações; *Bake* de clipe ou camada em keyframes.

Trocar de modo não converte nada: os dois mostram e editam as mesmas curvas. Os dois
passam pelo undo/redo.

### 8.10 Diferenciais próprios

- **Camadas não destrutivas** (animação do jogo + camadas do usuário com peso), coisa
  que o SFM só tem de forma limitada.
- **Prévia com o visual final** na viewport (Deadlock Illustrated + grading), sem
  renderizar para ver.
- **Fila de render**: vários shots ou o filme inteiro num vídeo só, com os cortes do
  Clip Editor.
- **Projeto em texto** (`.ron`), legível e versionável.
- **Nome e tema visual próprios** (nome definitivo a escolher; "Studio" é provisório).

## 9. Marcos (ordem de construção)

1. Workspace + janela winit/egui/wgpu com viewport vazia e grade.
2. `studio-tools`: detecção e instalação com hash.
3. `studio-assets`: achar o Deadlock, origem install/clone, extração pelo
   Source2Viewer-CLI, índice, navegador de assets.
4. Importar um herói pelo S2V-CLI e desenhar a malha parada (sem skinning).
5. Skinning + tocar um clipe de animação.
6. Filme → Shots, Clip Editor, câmera de trabalho × câmera do shot, salvar/abrir, undo.
7. Animation Set Editor, poses por osso, camadas, presets procedurais.
7a. Modo Clássico: seleção de tempo com falloff, gravação ao vivo, Simplificar.
7b. Modo Avançado: Graph Editor e Dope Sheet.
8. Luzes, sombras, material estilizado próprio em WGSL.
9. Export ffmpeg.
10. Ponte Blender.
11. Mapas com lightmaps, skybox e névoa como cenário.
12. Rig facial e partículas `.vpcf`.

Cada marco termina com algo que dá para ver ou rodar.

## 10. Testes

- `studio-core`, `studio-anim`: testes unitários (interpolação, curvas, undo, salvar/abrir
  ida e volta, `pose(t)` determinística).
- `studio-assets`: testes com um glTF pequeno feito à mão (sem assets da Valve no repo);
  detecção da Steam testada com pastas falsas.
- `studio-render`: teste de render offscreen sem janela comparando com imagem de
  referência (tolerância), rodando no adaptador de software quando não houver GPU.
- `studio-export`: exportar 10 quadros de uma cena de teste e conferir a contagem de quadros.
- CI: Linux e Windows.

## 11. Decisões do usuário

- Programa novo, com Rust como cabeça do projeto.
- Motor próprio com wgpu + egui (abordagem 2).
- Viewport e render próprios; Blender opcional (Cycles RT, `.blend`).
- Linux e Windows 10/11.
- Ferramentas e papéis conforme a tabela da seção 5, incluindo instalação automática em
  `tools/` e o clone único dos VPKs em `vpk_mirror/`.
- Formatos de saída: MP4, WebM, MOV, JPG.
- Identidade própria, baseada no Source Filmmaker original e no SourceOpenFilm.
- Manter o legado da animação do SFM (Modo Clássico) e ter um modo avançado por
  keyframes (Modo Avançado).
- Projeto independente, criado do zero. SourceOpenFilm e SFM só como referência.

## 12. Decisões minhas (podem ser corrigidas)

- Os dois modos de animação editam as mesmas curvas (sem conversão ao trocar).
- Estrutura Filme → Shots, Clip Editor, Animation Set Editor e câmera de trabalho do SFM.
- Diferenciais da seção 8.10.
- Nome provisório **Studio** e workspace com 7 crates (seção 7).
- Formato de cena em RON; fps padrão 30.
- Interface em pt-BR.
- Hash SHA-256 obrigatório nos downloads de `tools/`.
- Material estilizado próprio para imitar o visual do Deadlock.
- Origem do jogo install/clone/auto (clone opcional).
- Mapas como cenário a partir do marco 11; rig facial e partículas no marco 12.
- Licença fica em aberto até você escolher; o repositório começa sem arquivo LICENSE.

## 13. Fica a critério de quem constrói

- Crates auxiliares (glam, winit, egui-wgpu, ron, serde, gltf, rfd, anyhow/thiserror).
- Detalhes de layout dos painéis.
- Os parâmetros exatos do Source2Viewer-CLI (conferir com `--help` na versão fixada).
- Skinning em compute ou vertex shader.
