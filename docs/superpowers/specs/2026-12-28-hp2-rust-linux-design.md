# HP2-Recompiled Rust + Linux Port — Design Spec

**Data:** 2026-12-28
**Base:** `Barthes-Recompiled/HP2-Recompiled` (clone local em `<workdir>/HP2-Recompiled`)
**ISO USA:** `<workdir>/Harry Potter and the Chamber of Secrets (USA).iso` (nunca commitada nem copiada para dentro do repositório git; extração em `HP2-Recompiled/game/`, já ignorado pelo `.gitignore`)

## Objetivo

Executar *Harry Potter and the Chamber of Secrets* (Xbox, XDK 5028, NTSC-U) nativamente no Linux (CachyOS/Arch x86_64) com os subsistemas de host portados incrementalmente para Rust idiomático e seguro: janela `winit`, renderizador `wgpu` (Vulkan), overlay `egui`, áudio `cpal`, input `gilrs` + teclado/mouse e configuração `hpcos.toml` (`serde` + `toml`).

## Escopo e abordagem

Port **incremental em fatias verticais** (sem reescrita big-bang):
1. O pipeline Python (`tools/`) e os arquivos gerados (`port/src/recomp/gen/*.c`) permanecem inalterados.
2. O runtime C `xboxrecomp` (`src/`) e os overrides `port/src/hle_*.c` que não dependem de D3D12/XAudio2 permanecem compilados como bibliotecas estáticas ligadas via FFI ao binário Rust `hp2-bin` no Linux.
3. Os subsistemas específicos de Windows (`main.c`, `hle_dsound.c`, camada `app/`, `renderer/gpu/d3d12.cpp`, `ImGui DX12/Win32`) são substituídos por crates Rust no workspace `rust/`.
4. Nenhum arquivo C/C++ Windows existente é removido; a árvore Windows continua íntegra como referência de paridade.

## Workspace Rust (`rust/`)

```text
rust/
  Cargo.toml              # workspace (edition = "2021", resolver = "2")
  rust-toolchain.toml     # pinado em stable (1.101.0 local)
  crates/
    hp2-config/           # Settings (hpcos.toml), env RECOMP_*, linhas de menu (rows)
    hp2-ffi/              # ABI #[repr(C)], GuestMem seguro, catch_unwind, bindings C xboxrecomp
    hp2-audio/            # Decodificador Xbox ADPCM (64 frames/bloco) + mixer HLE + saída cpal
    hp2-input/            # Estado do gamepad Xbox, deadzone/sensibilidade/remap, gilrs + kbm
    hp2-gpu/              # Backend gráfico wgpu (Vulkan no Linux), pipeline/shaders WGSL
    hp2-ui/               # Overlay F10 e start menu em egui sobre wgpu
    hp2-bin/              # Executável Linux: winit, crash handler SIGSEGV/SIGBUS, boot XBE, threads
```

## Fronteira FFI (`hp2-ffi`)

- Tipos compartilhados com C usam `#[repr(C)]`. Nenhum `Vec`, `String` ou `Box` cruza a fronteira.
- Toda função `extern "C"` exportada pelo Rust envolve o corpo em `std::panic::catch_unwind` para impedir unwind UB através de C.
- Todo bloco `unsafe` documenta suas invariantes com `// SAFETY:`.
- `GuestMem` encapsula `g_xbox_mem_offset` e valida faixa antes de retornar slices ou ler/escrever tipos primitivos.
- `build.rs` no `hp2-bin` compila/liga o runtime C POSIX (`xbox_kernel`, `platform`, etc.) e os objetos de `port/src/recomp/gen/*.c` com `-O2` (respeitando a regra anti-hoisting de TLS verificada por `port/tools/check_tls_refs.py`).

## Fatias verticais

1. **Fatia 0 — Fundação + XBE + Workspace Rust**: extrair `default.xbe` e demais arquivos da ISO com `tools.xiso`, rodar `port/regen.sh` em `.venv` com `capstone`, criar workspace `rust/` (`hp2-config`, `hp2-ffi`, `hp2-audio`, `hp2-input`, `hp2-gpu`, `hp2-ui`, `hp2-bin`) com testes unitários passando.
2. **Fatia 1 — Subsistemas puros testáveis em Rust**:
   - `hp2-config`: leitura/gravação de `hpcos.toml` compatível com o Windows, overrides `RECOMP_*`, tabela `rows` e defaults.
   - `hp2-audio`: decodificador Xbox ADPCM (64 frames por bloco de 36 bytes) validado contra os vetores de `tests/adpcm_decode` + mixer software 48 kHz (estéreo/5.1) + backend `cpal`.
   - `hp2-input`: conversão de teclado/mouse + `gilrs` para `XboxGamepad`, deadzone radial, sensibilidade, inversão de eixo, remapeamento de botões e `one_player` merge.
3. **Fatia 2 — Renderizador `wgpu` + UI `egui`**:
   - `hp2-gpu`: inicialização Vulkan via `wgpu`, superfície `winit`, clears (`color`, `depth`, `stencil`), quad/vertex pipeline WGSL, upload de texturas/swizzle básico, aspect ratio (4:3 / 16:9 / stretch), gamma e `Present`.
   - `hp2-ui`: painel F10 + start menu em `egui` conectado diretamente ao `hp2-config`.
4. **Fatia 3 — Linkagem completa e boot Linux**:
   - Adaptar os `port/src/hle_*.c` para compilar em Linux (usando `platform/xbox_winnt.h` no lugar de `<windows.h>` quando não `_WIN32`).
   - Implementar entry point Linux em `hp2-bin` (`SIGSEGV`/`SIGBUS` altstack + APU trap hook, `load_xbe`, `xbox_MemoryLayoutInit`, `xbox_kernel_init`, `xbox_path_init`, `xbox_kernel_bridge_init`, `xbe_entry_point` em thread dedicada enquanto `winit` roda na thread principal).
   - Validar build completo, testes C POSIX + `cargo test` + `cargo clippy` + execução real com `game/default.xbe`.

## Critérios de sucesso / Gates de paridade

- `tools.xiso` extrai `game/default.xbe` com SHA-1 `dd881f2c786464046f705bbe21f222e847d970ce` (USA NTSC-U).
- `port/regen.sh` conclui sem erros gerando `port/src/recomp/gen/*.c`.
- `cargo test --workspace` passa (config, FFI/GuestMem, ADPCM, input, GPU headless/state).
- `cargo build --release` gera o binário Linux `hp2-bin` ligado ao `xboxrecomp` + `gen/*.c`.
- `port/tools/check_tls_refs.py` não reporta hoisting de TLS inválido.
- Execução real do binário no Linux abre a janela `wgpu`/Vulkan (F10 abre o overlay `egui`), inicializa memória/kernel Xbox e avança no boot de `default.xbe`.

## Fora de escopo nesta entrega

- Criar fork público no GitHub (aguarda confirmação futura do usuário).
- Reescrever o pipeline Python `tools/` em Rust.
- Reescrever 100% dos ~160 overrides C e do `xboxrecomp` kernel em Rust em uma única passada.
- Suporte a disc PAL (só temos a ISO USA aqui) ou trainer Win32.
