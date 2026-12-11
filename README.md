[English version](README.en.md)

# Okami HD — 60 FPS & Visual Clean-Up (`dinput8.dll`)

[![Platform](https://img.shields.io/badge/platform-Windows%20x64%20(Steam)-blue)](#instalação-rápida)
[![Language](https://img.shields.io/badge/rust-pure%20std%20%2B%20Win32%20FFI-orange)](#compilar-do-código-fonte)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

Proxy DLL (`dinput8.dll`) escrito em **Rust puro** (zero dependências externas, apenas FFI Win32 nativo) para **Ōkami HD (PC / Steam, x64)**.

Desbloqueia os **60 FPS nativos** do motor (`main.dll`), corrige bugs de velocidade/física/VFX causados pela taxa dobrada e desativa o **Motion Blur** e o **Bloom** em tempo real — **sem modificar nenhum arquivo original do jogo no disco**.

---

## Recursos

### Desbloqueio para 60 FPS Nativos
- Ativa o divisor nativo de VBlank em `main.dll` (`vblank_div = 1`, `fps_byte = 60`, `delta_scale = 0.5f`).
- Exibe o modo atual e o FPS real na barra de título da janela (opcional).
- Alternância instantânea entre **60 FPS** e **30 FPS** durante o jogo (`F9` para alternar, `F8` para segurar em 30 FPS).

### Correções de Movimento, Física e Efeitos (60 FPS = 1.00× velocidade real)
O motor original de Ōkami foi projetado em cima de ticks de 30 Hz. Mesmo com o suporte parcial a 60 FPS que a Capcom deixou em `main.dll`, vários subsistemas ficavam acelerados (2×) ou quebrados pela metade. O mod corrige via scan dinâmico de AOB e detours/patches em memória:
- **Caminhada e corrida da Amaterasu (todos os 3 níveis):** corrige integração de posição XZ, taxa de reprodução da animação de caminhada (`anim_speed`), temporizadores de avanço de nível da corrida, bug vanilla do **Nível 3 de corrida** que dividia a velocidade ao meio em `delta_scale = 0.5`, e a taxa de curva em corrida.
- **Pulo e Wall-Jump:** ajusta temporizadores de salto e corrige a dupla divisão de impulso vertical no wall-jump.
- **Efeitos visuais / Partículas globais (VFX):** ativa o divisor nativo de 30 Hz do `VFX Pool 2` (`0x978F50 = 2` em 60 FPS / `0` em 30 FPS), sincroniza o `VFX Pool 1` em fase e evita redução dupla (15 Hz) nos emissores `esp03`, `esp05` e `esp17` — mantendo a renderização a 60 FPS.
- **Potes quebráveis e itens coletáveis (`cCarryObj` / `cItemObj`):** normaliza para 30 Hz a física de estilhaçamento/arremesso/flutuação de potes e o salto, quique, rotação e piscada das moedas/itens que caem no chão, mantendo fluido a 60 FPS o transporte de objetos na boca da Amaterasu.

### Limpeza Visual (Funciona em 60 FPS e 30 FPS)
- **`disable_motion_blur = true` (padrão):** remove exclusivamente o passe de acúmulo de frame (`0x3DA440` / `PIXEL_SHADER_TEXABLEND`), eliminando o efeito fantasma/"rastro" ao mover a câmera sem afetar o Pincel Celestial, HUD ou cutscenes.
- **`disable_bloom = true` (padrão):** remove o passe de brilho estourado (`0x3D6D80` / `PS_BeforeBloom` + `PS_Bloom` + `PS_Decal`).
- **`disable_dof_blur = false` (opcional):** permite remover também o desfoque de profundidade de campo distante (`Bokashi`, `0x3D5BE0`).
- **Dica:** nas opções gráficas do próprio jogo, você também pode reduzir/desligar o **Filtro / Paper Filter** se quiser remover a textura de papel sobre a tela.

---

## Instalação Rápida

1. Baixe o arquivo `okami-hd-60fps-v0.1.0.zip` na página de [**Releases**](https://github.com/alexdzindzik/okami-hd-60fps/releases).
2. Extraia **`dinput8.dll`** para a pasta raiz do jogo (onde fica `okami.exe`, por exemplo `C:\Program Files (x86)\Steam\steamapps\common\Okami`).
3. Abra o jogo normalmente pela Steam.
4. Na primeira execução, o mod cria automaticamente os arquivos `okami_60fps.ini` e `okami_60fps.log` na pasta do jogo (ou copie o `okami_60fps.ini` do `.zip` se quiser personalizar antes de abrir).

### Desinstalação
Basta apagar o arquivo `dinput8.dll` (e, se quiser, `okami_60fps.ini` e `okami_60fps.log`) da pasta do jogo. Nenhum arquivo original do jogo é alterado.

---

## Teclas de Atalho (Padrão)

| Tecla | Ação |
|---|---|
| `F9` | Alterna instantaneamente entre **60 FPS** e **30 FPS** |
| `F8` *(segurar)* | Mantém em **30 FPS** enquanto pressionada |
| `F10` | Recarrega o `okami_60fps.ini` ao vivo sem reiniciar o jogo |

---

## Configuração (`okami_60fps.ini`)

Edite o arquivo com o jogo aberto e aperte **`F10`** para aplicar na hora:

```ini
[General]
; Inicia o jogo ja com 60 FPS ativado (true/false)
enabled = true

; Corrige velocidade de corrida, animacao de caminhada, timers de dash, wall-jump, VFX e potes em 60 FPS (true/false)
fix_movement_physics = true

; Remove o motion blur / efeito fantasma da camera (true/false)
disable_motion_blur = true

; Remove o desfoque de fundo / profundidade de campo - Bokashi (true/false)
disable_dof_blur = false

; Remove o brilho/glow excessivo - Bloom (true/false)
disable_bloom = true

; Alterna instantaneamente entre 60 FPS e 30 FPS durante o jogo (padrao: F9)
toggle_key = F9

; Segura em 30 FPS enquanto a tecla estiver pressionada (use NONE para desativar)
hold_30fps_key = F8

; Recarrega este arquivo .ini sem reiniciar o jogo (padrao: F10)
reload_key = F10

; Emite um bipe discreto ao alternar entre 60 FPS e 30 FPS (true/false)
beep_on_toggle = true

; Mostra o modo e o FPS medido na barra de titulo da janela (true/false)
show_fps_in_title = true

; Grava diagnosticos em okami_60fps.log na pasta do jogo (true/false)
enable_log = true

; Grava telemetria de movimento a cada 500ms no log para diagnostico (true/false)
debug_telemetry = false
```

> **Quer apenas a limpeza visual a 30 FPS nativos (ou usar Lossless Scaling)?** Basta definir `enabled = false` no `.ini` e manter `disable_motion_blur = true` e `disable_bloom = true`.

---

## Limitações Conhecidas

Ōkami HD possui centenas de classes específicas herdadas da era de 30 FPS (minigames como pesca/escavação, inimigos/chefes específicos e scripts pontuais de cutscene). Os sistemas centrais e globais (movimentação, partículas/VFX, potes e itens) já estão corrigidos, mas caso encontre algum minigame ou evento específico acelerado, aperte **`F9`** (ou segure **`F8`**) para alternar para **30 FPS** na hora e depois volte para **60 FPS**.

---

## Compilar do Código-Fonte

Requisitos:
- Windows x64 com Rust (`x86_64-pc-windows-msvc`) + Visual Studio Build Tools (linker MSVC para `.def`).

```powershell
# Opcional: aponte para a pasta do jogo para validar os testes AOB contra main.dll
$env:OKAMI_GAME_DIR = "C:\Program Files (x86)\Steam\steamapps\common\Okami"
cargo test

# Build release (gera target\release\dinput8.dll)
cargo build --release

# Deploy direto na pasta do jogo (auto-detecta SteamLibrary ou aceita -GameDir)
powershell -NoProfile -ExecutionPolicy Bypass -File ".\deploy.ps1"
```

---

## Licença

Distribuído sob a licença [MIT](LICENSE).
