# mud-rs
<img width="1897" height="980" alt="image" src="https://github.com/user-attachments/assets/3187c333-bdf2-4512-871e-582c810e502b" />

MUD (juego de rol por texto) modular escrito en Rust, con interfaz de terminal
(TUI), mundo generado por semilla, simulación propia y servidor TCP opcional
para jugar en remoto. La conversación con los PNJ usa un endpoint local
compatible con la API de OpenAI (llama.cpp, LM Studio, …); sin él, el juego
sigue siendo jugable con plantillas.

<img width="1872" height="976" alt="image" src="https://github.com/user-attachments/assets/9d9fd42a-2cf8-4b70-85c7-33d0914b8458" />


## Requisitos

- Rust estable (edición 2021).
- Linux: `libasound2-dev` y `pkg-config` para el audio (`rodio`/`cpal`).
- Opcional: un servidor de IA local en `http://127.0.0.1:8083`.

## Compilar y jugar

```bash
cargo build --release
./target/release/mud-rs
```

Al arrancar suena la música (`src/music/inicio.mp3`), se muestra el splash y
empieza la partida. Si no hay dispositivo de audio, el juego continúa sin sonido.

## Controles

| Tecla | Acción |
| --- | --- |
| Escribir + `Intro` | Enviar el comando |
| `Backspace` | Borrar un carácter |
| `Esc` / `Supr` | Limpiar la línea |
| `↑` / `↓` | Desplazar el historial una línea |
| `PgUp` / `PgDn` | Desplazar diez líneas |
| `Inicio` / `Fin` | Ir al principio / final del historial |
| `Ctrl+C` | Salir en cualquier momento |

Al terminar la partida (salir, morir o encontrar el tesoro), `Intro` o `Esc`
cierran la TUI.

## Comandos

`ayuda` lista el registro completo. Los principales:

- `mirar` — describe la sala actual.
- `ir <dirección>` — `n`, `s`, `e`, `o`, `arriba`, `abajo` (también `norte`, `sur`…).
- `examinar <objeto>` — detalles de un objeto o criatura.
- `coger <objeto>` / `soltar <objeto>` — gestionar el inventario.
- `inventario` — lo que llevas encima.
- `tiempo` — reloj y clima del mundo (alias `hora`).
- `hablar <persona> [mensaje]` — conversación con un PNJ (IA local si está configurada).
- `atacar <criatura>` — combate.
- `salir` — terminar la partida.

## Servidor TCP (jugar en remoto)

El servidor arranca por defecto en `0.0.0.0:2323` y comparte el mismo mundo y
el mismo registro de comandos que la partida local; los eventos del mundo
simulado llegan a los clientes con el prefijo `[mundo]`.

```bash
# cambiar la dirección/puerto
MUD_TCP_ADDR=127.0.0.1:4000 ./target/release/mud-rs

# desactivar la red y jugar solo en local
./target/release/mud-rs --sin-red      # o --no-net
```

Conectarse desde otra máquina:

```bash
nc <host> 2323      # o: telnet <host> 2323
```

El servidor pide un nombre (máximo 24 caracteres) y a partir de ahí se juega
con los mismos comandos. Si el puerto no se puede abrir, la partida local
continúa sin red.

## IA local (opcional)

| Variable | Por defecto | Uso |
| --- | --- | --- |
| `MUD_AI_URL` | `http://127.0.0.1:8083/v1/chat/completions` | Endpoint compatible con OpenAI |
| `MUD_AI_MODEL` | `Qwen4-chat` | Nombre del modelo |
| `MUD_AI_KEY` | *(sin valor)* | Clave `Authorization: Bearer`; **obligatoria** para usar la IA |

Sin `MUD_AI_KEY` (o si el servidor no responde) los PNJ usan las plantillas
locales de `src/ai/mod.rs` y el juego no se bloquea.

```bash
MUD_AI_KEY=123456 ./target/release/mud-rs
```

## Estructura

```
src/world     mapa, salas, objetos, criaturas, reloj, clima e historia
src/player    estado del jugador (posición, inventario, vida)
src/command   parser y registro de comandos
src/engine    lógica del juego, mundo compartido y simulación (hilo propio)
src/tui       interfaz de terminal: splash, crónica, estado y mapa
src/ui        cola de mensajes con estilo que consume la TUI
src/ai        cliente de IA local y prompts de los PNJ
src/net       servidor TCP asíncrono (tokio) para aventureros remotos
src/util      utilidades (generador aleatorio)
```

## Pruebas

```bash
cargo test
```

El CI (`.github/workflows/ci.yml`) ejecuta `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings` y `cargo test` en cada push y PR.
