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
el **menú de arranque**: nueva partida, continuar la guardada o escribir una
semilla. Si no hay dispositivo de audio, el juego continúa sin sonido.

## Nueva partida, semilla y continuar

El menú (↑/↓ + Intro) ofrece cuatro opciones:

- **Nueva partida** — usa el reino compartido ya guardado en SQLite; si
  todavía no existe, genera uno nuevo al azar.
- **Continuar partida** — retoma el guardado automático (solo si existe).
- **Elegir semilla** — escribe `a1b2` (hexadecimal) o `42` (decimal) para
  repetir un reino concreto; esa semilla pasa a ser la del reino compartido.
  La semilla aparece en la crónica como `Mundo #<hex>`, así que se puede
  apuntar y compartir.
- **Salir**.

Cuando hay partidas anteriores, bajo las opciones aparece el panel **Récords**:
la última partida (reino, semilla y cómo acabó), los mejores mundos con su
nivel, bajas y salas, y el total de partidas y victorias. Cada semilla se
compara consigo misma, así que se puede repetir un reino y batir la marca.

## Guardar y continuar

La partida se guarda sola después de cada acción, en
`$XDG_DATA_HOME/mud-rs/partida.json` (o `~/.local/share/mud-rs/partida.json`).
La variable `MUD_SAVE_FILE` cambia la ruta.

El archivo guarda la semilla y solo lo que cambia al jugar: posición, vida,
inventario, nivel, misiones, objetos del suelo, criaturas, reloj, clima y
turnos. Al cargar se regenera el mapa desde la semilla y se aplica encima ese
estado, así que el archivo es pequeño y legible.

`salir` guarda antes de cerrar la TUI. Morir o recuperar el tesoro
borra el guardado: no se puede reanudar una partida perdida.

El formato está versionado (`VERSION` en `src/save/mod.rs`). Las partidas de
versiones anteriores se **migran al cargar** (la v1, por ejemplo, no guardaba
las salas exploradas y se rellena con la actual; la v3 añadió los turnos); solo
se rechaza una partida escrita por un juego más nuevo, avisando al empezar.

Los **récords** van aparte, en `records.json` junto al guardado (o donde diga
`MUD_RECORDS_FILE`). No se borran al morir, se agrupan por semilla para
comparar partidas del mismo mundo y se actualizan al terminar cada partida,
incluida la última jugada.

## Sprites (opcional)

El panel de escena muestra lo que hay en la sala actual con sprites de píxeles
dibujados mediante medios bloques (`▀`). Las imágenes se buscan en
`src/sprite/assets/` y, si no están, en `assets/sprites/` (se cargan una sola
vez al arrancar):

| Archivo | Se usa para |
| --- | --- |
| `enemigo.png` | Criatura hostil presente en la sala |
| `aventurero.png` | PNJ amistoso |
| `cofre.png` | Objeto (o el tesoro) en el suelo |
| `mapa.png` | Sala sin criaturas ni objetos |

También valen los nombres `monster`, `villager`, `chest` y `landmark`
(`paraje` para el último). Las ilustraciones pueden venir en alta resolución
y con fondo transparente o blanco: se recorta el margen y se reducen a 20
píxeles de lado, porque a 1×2 píxeles por celda los detalles se pierden.
Si falta una imagen se usa el arte procedural de 8×8 que trae el juego.
Los parajes se reducen a 32 píxeles de lado y se pintan atenuados: el mapa
hace de fondo del panel y el nombre de la sala va en el título. Las criaturas
y objetos se posterizan a 5 niveles por canal y llevan un contorno oscuro de
un píxel, para que la silueta se lea a 20 píxeles.

Los aventureros conectados por TCP también reciben el sprite de la sala
tras `mirar` o `ir`, escrito con color ANSI de 24 bits (requiere un cliente
que interprete secuencias ANSI).

## La pantalla

Arriba a la izquierda, la tarjeta **Reino** resume el ambiente (reino, hora y
clima), la exploración (salas visitadas/total, hostiles y turnos) y las
misiones: la principal con su avance (`hechos/total`) y cada paso marcado
(`✓` cumplido, `◇` pendiente), y una línea por encargo secundario. Debajo va
la **Crónica** con lo que responde el juego; a la derecha, **Estado**,
**Escena** y **Mapa**.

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
- `usar <objeto>` — aplica el efecto de una poción, bomba o elixir (consume el objeto).
- `inventario` — lo que llevas encima, con el efecto de cada objeto.
- `misiones` — diario con la aventura principal y las secundarias (alias `diario`).
- `tiempo` — reloj y clima del mundo (alias `hora`).
- `hablar <persona> [mensaje]` — conversación con un PNJ (IA local si está configurada).
- `decir <mensaje>` — habla a los aventureros de tu sala (alias `di`, `say`).
- `gritar <mensaje>` — anuncia algo a todo el reino conectado.
- `quien` — lista los aventureros conectados y la sala en la que están.
- `dar <objeto> a <jugador>` — regala un objeto a alguien de la sala.
- `vender <objeto> a <jugador> [por <precio>]` — cobra en oro (si el otro no paga, no hay trato).
- `comprar <objeto> de <jugador> [por <precio>]` — paga con tu bolsa un objeto ajeno.
- `ofrecer <objeto> a <jugador> [por <precio>]` — publica una oferta pendiente (el objeto queda en depósito).
- `ofertas` — lista las ofertas que esperan tu respuesta y las que publicaste (alias `mercado`).
- `aceptar <n>` / `rechazar <n>` — responde a una oferta; el vendedor también puede retirarla.
- `rechazar <jugador>` — rechaza una rendición: no cobras rescate y no hay tregua.
- `atacar <criatura>` — combate.
- `rendirse [jugador]` — en PvP, pides perdón a quien te ataca y ofreces un rescate (alias `perdon`).
- `perdonar [jugador]` — aceptas una rendición: cobras el rescate y das tregua.
- `ranking` — bajas PvP acumuladas, guardadas en SQLite (alias `bajas`, `pvp`).
- `huir` — escapa a una salida al azar; si falla, el enemigo golpea.
- `salir` — terminar la partida.

## Misiones

Cada partida genera una **aventura principal** (escuchar a la guía de la plaza,
derrotar al guardián y recuperar el tesoro) y dos **secundarias**: cazar tres
criaturas y conseguir el colmillo del guardián. Las completadas entregan un
objeto usable y se marcan en el diario.

El mundo sigue siendo abierto: cada paso es una condición sobre el estado
(hablar, derrotar, llevar algo), no un guion cerrado. Puedes hacerlas en
cualquier orden, ignorarlas y encontrar el tesoro por tu cuenta. El panel de
estado muestra el objetivo activo y `misiones` el diario completo.

## Progresión

Cada criatura derrotada da experiencia según su vida (`vida / 2 + 3`) y oro
(`vida / 3 + 2`), que se suma a la bolsa. La bolsa empieza con 100 monedas y
se usa para comprar objetos a otros aventureros; se muestra en `Estado` e
`inventario`, y sobrevive a la desconexión gracias a SQLite. Al
subir de nivel el aventurero gana **+4 de vida máxima** (y se cura lo mismo) y
**+1 de fuerza**; la experiencia que falta para el siguiente nivel crece con
el nivel. El panel de estado muestra `Nivel N · x/y XP`.

## Final de partida

Al morir o recuperar el tesoro la TUI se cierra y aparece el **epílogo**:
resultado (victoria o derrota), nombre, mundo, tiempo jugado, acciones,
salas exploradas, bajas, nivel con su XP y oro. `Volver al menú` empieza otra
partida o retoma la guardada; `Salir` cierra el juego. El orden completo es
**splash → menú → partida → epílogo → menú**.

## El mundo no se queda quieto

Las criaturas hostiles marcadas como perseguidoras te siguen entre salas
vecinas: en cada acción tienen un 45 % de probabilidad de entrar en la tuya,
y la primera que entra te alcanza con un golpe. El guardián del tesoro no se
mueve de su sala. Huir (`huir`) sigue siendo la salida cuando la cosa se pone
fea.

## Servidor TCP (jugar en remoto)

El servidor arranca por defecto en `0.0.0.0:2323` y comparte el mismo mundo y
el mismo registro de comandos que la partida local; los eventos del mundo
simulado llegan a los clientes con el prefijo `[mundo]`.

Todo lo que llega por la red se **sanea antes de guardarse**: nombres de
hasta 24 caracteres y mensajes de hasta 240, sin secuencias ANSI ni
caracteres de control (se convierten en un espacio y los repetidos se
funden). Así nadie puede romper la crónica de los demás con escapes de
terminal. Además, cada línea del protocolo está limitada a **512 bytes**:
una línea más larga se descarta y esa conexión se cierra sin afectar al
resto de jugadores.

### Portal del Reino (conectar a una simulación)

El mapa tiene una sola puerta al reino compartido: la sala **Portal del
Reino**, en el extremo inferior derecho (se dibuja y se nombra así). Mientras
la TUI esté fuera de ella se juega en solitario: su aventurero no aparece en
`quien` ni en el mapa compartido, no recibe chat ni PvP, y `decir`/`gritar`
recuerdan que hay que entrar en el portal.

Al pisarlo la TUI se **conecta por TCP** a una simulación y juega dentro de
esa simulación como un aventurero más: el mapa, la sala, el estado, las
criaturas, los objetos, el reloj y el chat que se ven son los suyos, y los
comandos se ejecutan allí. Por defecto el portal entra en el servidor que
arranca la propia TUI; `MUD_REMOTE_ADDR` permite apuntar a cualquier otra
simulación:

```bash
# jugar contra un servidor que ya está en otra máquina
MUD_REMOTE_ADDR=192.168.1.20:2323 ./target/release/mud-rs
```

La tarjeta de estado muestra `Reino compartido: conectado`. Al salir de la
sala del portal **en esa simulación** (o al escribir `desconectar`) la TUI se
desconecta y vuelve a su mundo local, en la misma sala donde estaba; no se
pierde la partida. Si el nombre ya está en uso o el servidor no responde, se
avisa y se sigue en solitario.

### Descubrimiento automático (P2P)

Cada simulación (la TUI con su servidor o `--servidor`) se anuncia cada 2
segundos por **UDP broadcast** en el puerto **23233** (`MUD_DISCOVERY_PORT`
para cambiarlo), con su reino, dirección TCP, semilla y número de jugadores.
La TUI escucha esos latidos y, al pisar el portal, abre un **selector**:

```text
┌ Portal del Reino · simulaciones ─────────────┐
│ Elige a qué simulación entrar:                │
│  ▸ Ferroluz · este servidor · 10.0.0.2:2323   │
│    Eldoria · 203.0.113.9:2323 · 3 jug.        │
│ ↑/↓ elegir · Intro conectar · r actualizar    │
└───────────────────────────────────────────────┘
```

Se navega con **↑/↓**, **Intro** conecta y **Esc** vuelve al juego sin conectar.
Escribe para **filtrar**: las palabras buscan en el reino y la dirección, y un
número (o `N+`) exige al menos esos jugadores; por ejemplo `eldoria 2` o `3+`.
**⌫** borra el filtro y **F5** refresca la lista; **F4** abre el panel de
ocupación del relay. Los latidos caducan a los 8
segundos, así que la lista refleja lo que está vivo ahora mismo. También se
puede usar `reinos` para ver la lista en la crónica y `conectar <n>` para
entrar sin el selector; `MUD_REMOTE_ADDR` sigue teniendo prioridad sobre todo
lo demás.

### Descubrimiento en internet (emparejador)

El broadcast solo llega a la red local. Para encontrarse entre redes distintas
el binario incluye un **servidor de emparejamiento**: los MUD se registran en
él con su dirección pública y cualquier TUI pide allí la lista de salas. La
partida sigue siendo directa entre cliente y servidor.

```bash
# en una máquina con IP pública o un VPS
MUD_MATCH_BIND=0.0.0.0:24000 ./target/release/mud-rs --emparejamiento

# en cada simulación que quiera anunciarse (y en la TUI que quiera verlas)
MUD_MATCHMAKER=203.0.113.5:24000 ./target/release/mud-rs --servidor
MUD_MATCHMAKER=203.0.113.5:24000 ./target/release/mud-rs

# si el servidor está detrás de NAT, anuncia su dirección pública
MUD_PUBLIC_ADDR=203.0.113.5:2323 MUD_MATCHMAKER=203.0.113.5:24000 ./target/release/mud-rs --servidor
```

La TUI consulta el emparejador automáticamente al abrir el portal y mezcla sus
salas con las descubiertas por UDP; el servidor renueva su registro cada 5 s y
el emparejador lo olvida a los 20 s si deja de latir. Sin una dirección de
emparejador (`MUD_MATCHMAKER`) el descubrimiento se queda en la red local: hace
falta un punto de encuentro público, que puede ser este mismo binario.

### Relay para servidores sin puerto abierto (NAT)

`--emparejamiento` también hace de **relay de datos**. Cada simulación con
`MUD_MATCHMAKER` mantiene varios túneles **salientes** hacia él y los conecta a sus
propias sesiones locales; cuando un cliente elige esa sala, el emparejador le
entrega un túnel y copia los bytes en ambos sentidos. El servidor no abre
ningún puerto hacia fuera y funciona detrás de NAT o cortafuegos.

La sala aparece en el selector con la marca `· relay N libres`; la TUI la usa
automáticamente (si la sala tiene relay, conecta por ahí; si no, directo).
Cada túnel es un jugador: al agotarse, el relay responde `ocupado` y el
servidor repone túneles al cerrarse cada partida. `MUD_RELAY_SLOTS` ajusta los
túneles simultáneos por simulación (por defecto 4, entre 1 y 32). El tráfico
pasa por el emparejador, así que conviene que tenga buen ancho de banda y
`MUD_PUBLIC_ADDR` ya no es necesario para jugar por relay.

### Seguridad: tokens por sala y TLS

Cada simulación puede proteger su sala con su propio **token**; no hay un
secreto compartido por todas. El token se guarda en el emparejador junto a la
sala y se exige al abrir túneles y al entrar:

```bash
MUD_ROOM_TOKEN=secreto-alfa MUD_MATCHMAKER=203.0.113.5:24000 mud-rs --servidor
MUD_ROOM_TOKEN=secreto-beta MUD_MATCHMAKER=203.0.113.5:24000 mud-rs --servidor
```

En el selector, las salas protegidas muestran `· con token`; al pulsar Intro
la TUI pide el token y propone `MUD_ROOM_TOKEN` si ya está definido. Un token
equivocado recibe `no autorizado` y no consume túnel. Las salas sin token
siguen abiertas.

Para cifrar tokens y partidas, arranca el emparejador con certificado y clave
PEM:

```bash
MUD_TLS_CERT=/etc/mud/cert.pem MUD_TLS_KEY=/etc/mud/key.pem \
  MUD_MATCH_BIND=0.0.0.0:24000 mud-rs --emparejamiento

# servidores y jugadores: TLS + CA que firmó el certificado
MUD_TLS=1 MUD_TLS_CA=/etc/mud/ca.pem MUD_TLS_SERVER_NAME=mud.example.com \
  MUD_ROOM_TOKEN=secreto-alfa MUD_MATCHMAKER=mud.example.com:24000 mud-rs --servidor
MUD_TLS=1 MUD_TLS_CA=/etc/mud/ca.pem MUD_TLS_SERVER_NAME=mud.example.com \
  MUD_MATCHMAKER=mud.example.com:24000 mud-rs
```

Sin `MUD_TLS_CA` se usan las raíces públicas del sistema (útil con un
certificado de Let's Encrypt). El certificado debe ser de servidor: si generas
uno autofirmado, no lo marques como CA; crea una CA y firma con ella (rustls
rechaza `CA:TRUE` como certificado final). `MUD_TLS_SERVER_NAME` permite un
certificado con nombre DNS aunque el emparejador se alcance por IP.

El emparejador también limita por IP: **32 conexiones simultáneas** (los
túneles y los clientes de un mismo NAT caben) y **120 peticiones cada 10 s**;
por encima responde `demasiadas peticiones` o cierra la conexión.

### Panel de ocupación

Con **F4** en el selector se abre el panel de métricas del relay: por sala
(reino, dirección, jugadores, túneles libres y si pide token) y por IP
(conexiones y peticiones en la ventana). Las métricas solo se exponen si el
emparejador define `MUD_MATCH_TOKEN`; en ese caso la TUI debe usar el mismo
valor para consultarlas. Sin ese token el panel es de solo lectura local y
responde a quien pregunte, así que en un VPS público conviene fijarlo.

El relay ve el tráfico descifrado de las partidas (termina TLS), así que debe
ser un servicio en el que confíes.

El reino **local** es uno solo: su semilla se guarda en la tabla `meta` de
SQLite y la comparten la TUI y el servidor que esta arranca, también entre
reinicios. Si el servidor sin TUI ya creó un reino, la TUI lo adopta al
arrancar. Elegir una semilla nueva en el menú cambia la del reino (reinicia el
servidor para que lo adopte); con el portal se puede entrar igualmente en
cualquier otra simulación.

### Modo servidor (sin TUI)

```bash
MUD_TCP_ADDR=0.0.0.0:2323 MUD_DB_FILE=mud.db ./target/release/mud-rs --servidor
```

No abre splash, menú ni interfaz: deja el reino escuchando y su simulación
en marcha (reloj, clima, PNJ) **sin aventurero local**. La semilla del
mundo se guarda en la tabla `meta` de SQLite la primera vez y se reutiliza
en los siguientes arranques, así que el reino es idéntico y los perfiles
vuelven a salas que siguen existiendo. También se activa con `--server`,
`--sin-tui` o `MUD_HEADLESS=1`, avisa por stdout de la dirección y la
semilla, y se detiene con Ctrl+C. No hay crónica local ni récords de
partida en este modo.

Dentro del portal, el aventurero de la TUI local es uno más: los clientes lo
ven («Aventurero está aquí»), pueden hablarle, ofrecerle tratos o atacarle, y
su crónica muestra el chat de la sala, los gritos y los privados, con los
demás aventureros presentes en la tarjeta de estado. Además avisa en la crónica
cuando alguien **entra o sale de tu sala** (`◉ Ana entra en la sala`), o de
quién hay al llegar a una sala nueva. También avisa cuando alguien aparece
en una **sala contigua dibujada en el mapa**: `◉ Zoe entra en Encinar
Torcido (sala cercana)`. Si quien entra ya te había **atacado antes** en
esta aventura, la línea sale en rojo y negrita con `Ya te atacó antes`, y
se sigue recordando aunque se cambie de sala. Lo que escribas con `decir`
o `gritar` les llega en menos de medio segundo.

El **mapa** también es compartido: cada aventurero conectado aparece en su
sala con la inicial de su nombre (o con un número si hay varios), esté
donde esté del reino. Tú sigues marcado en verde, con `@` cuando estás solo
y con tu compañía cuando no, y bajo el mapa una **leyenda** aclara las
iniciales con el nombre completo y la sala: `Zoe (Plaza de Ventobria)`.
Si hay mucha gente, la leyenda ocupa hasta dos líneas y recorta con «…».

Los aventureros conectados **se ven y tratan entre sí**: `mirar` muestra
quién está en la sala con su nivel y vida, `quien` lista a todos, `decir`
habla a la sala, `gritar` a todo el reino y `dar`/`vender`/`comprar` mueven
objetos y oro entre inventarios. Cada sesión tiene su propio jugador, pero el
reino (salas, criaturas y presencias) es compartido. Los nombres no se pueden
repetir mientras alguien esté conectado.

También hay **PvP por rondas**: `atacar <aventurero>` golpea a otro jugador
de la misma sala (mismo daño que a las criaturas) y cuenta como un asalto. El
daño queda pendiente hasta que el rival actúa, y mientras no lo aplique **no
se le puede volver a golpear**: el segundo `atacar` responde «aún no ha
tenido su turno». Así cada golpe concede a la víctima un turno real para
responder, huir o rendirse, y el cooldown es exactamente ese turno, no un
reloj que pueda saltarse a base de clics. Al cambiar de sala el combate se
reinicia y el contador de asaltos vuelve a cero.

Si el rival cae, el vencedor recoge su inventario y su bolsa y gana
experiencia. No hay contraataque automático. Un golpe que iba a matar deja
al rival con **1 PS y un último turno**: si no huye, no ataca y no se rinde,
el siguiente golpe lo remata —y para darlo también hay que esperar a que el
herido juegue.

La rendición es una **oferta**, no un botón mágico: `rendirse` (alias
`perdon`) ofrece a quien te golpeó una cuarta parte de tu bolsa (mínimo 1 de
oro) y espera respuesta. El agresor decide:

- `perdonar <jugador>` — acepta, **cobra el rescate**, perdona el daño
  pendiente y concede una **tregua**: no puede volver a atacarte mientras no
  cambies de sala ni ataques a nadie.
- `rechazar <jugador>` — rechaza la súplica: **no cobra nada** y la tregua no
  existe, así que puede rematarte en el siguiente golpe si sigues ahí.

Mientras no responda no se cobra nada ni hay protección, y atacar rompe
cualquier rendición pendiente. Todo se anuncia en la sala, y mientras la
tregua dure la tarjeta de estado muestra «Tregua con …» con el nombre del
agresor que te perdonó.

Cada muerte en PvP suma al **ranking de bajas** (`ranking`, alias `bajas`),
que se guarda en SQLite y sobrevive a reiniciar el servidor. Es histórico
del servidor, no de una partida concreta: cada mundo nuevo genera otro
reino, así que un ranking que se borrara al empezar otra aventura no
serviría de nada. En la TUI local el comando no escribe en la crónica:
abre una **ventana flotante** centrada con el top 10, tu nombre
resaltado, y se cierra sola a los **2 segundos** sin gastar turno. Los
clientes TCP siguen recibiendo el listado como texto.

El **mercado** permite acuerdos sin prisa: `ofrecer` saca el objeto del
inventario y lo deja en depósito, `ofertas` lista las pendientes con su
número, y el comprador decide con `aceptar` o `rechazar` (el vendedor puede
retirarla con `rechazar`). Al aceptar se paga el precio desde la bolsa y el
objeto cambia de manos en ese momento. Las ofertas viven mientras ambas
sesiones estén conectadas: si el vendedor sale o muere, se cancelan y el
objeto vuelve a su inventario (o al botín, si lo mataron).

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

### SQLite (perfiles, chat y tratos)

Las partidas en red se apoyan en **SQLite** (`rusqlite` con SQLite incluido en
el binario), en `mud.db` junto al ejecutable; `MUD_DB_FILE` cambia la ruta.
Allí se guardan:

- `profiles` — nivel, bajas, oro, última sala y lo que llevaba encima de
  cada nombre, para que al reconectar se retome el personaje (la sala, si
  sigue existiendo).
- `meta` — la semilla del reino compartido, para que la TUI y el servidor
  generen siempre el mismo mundo.
- `messages` — el chat, con su sala y los privados; al entrar se muestran los
  últimos ecos de la sala de inicio.
- `trades` — cada venta o compra cerrada, con vendedor, comprador, objeto y
  precio.
- `pvp_kills` — cada baja PvP (quién, a quién y cuándo) y el ranking que
  alimenta, histórico del servidor para no perderse al cambiar de mundo.

Todo va etiquetado por reino, así que dos mundos no mezclan datos. Si el
archivo no se puede abrir, el servidor sigue funcionando sin persistencia.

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
src/world     mapa, salas, objetos, criaturas, reloj, clima, historia y estado social
src/player    estado del jugador (posición, inventario, vida)
src/command   parser y registro de comandos (incluye mercado y PvP)
src/engine    lógica del juego, mundo compartido y simulación (hilo propio)
src/save      guardado con migración, borrado al terminar y récords
src/tui       interfaz de terminal: splash, menú, tarjeta, crónica, estado, escena y mapa
src/sprite    sprites de píxeles (widget de la TUI y salida ANSI telnet)
src/ui        cola de mensajes con estilo que consume la TUI
src/ai        cliente de IA local y prompts de los PNJ
src/net       servidor TCP asíncrono (tokio), sesiones, chat y SQLite
src/util      utilidades (generador aleatorio)
```

## Pruebas

```bash
cargo test
```

El CI (`.github/workflows/ci.yml`) ejecuta `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings` y `cargo test` en cada push y PR.
