//! Tablas de contenido usadas por la generación procedural.

/// Nombres posibles del reino.
pub(super) const KINGDOMS: [&str; 8] = [
    "Valdornia",
    "Eldoria",
    "Brumaria",
    "Cormarth",
    "Ferroluz",
    "Ventobria",
    "Aldehir",
    "Marchenegra",
];

/// Tesoros que el jugador debe recuperar.
pub(super) const TREASURES: [&str; 6] = [
    "la Corona de Espinas",
    "el Cáliz de Bruma",
    "la Gema del Alba",
    "el Ídolo de Hueso",
    "el Diario del Último Rey",
    "la Llave de Marfil",
];

/// Criaturas que custodian el tesoro.
pub(super) const GUARDIANS: [&str; 6] = [
    "Grumak el Rancio",
    "la Sombra de Vheln",
    "Tharn el Tuerto",
    "Madre Liquescencia",
    "el Coleccionista",
    "Colmillosín",
];

/// Nombres de salas generadas (sin repetir dentro de una partida).
pub(super) const PLACES: [&str; 14] = [
    "Bosque Umbrío",
    "Colina de los Cuervos",
    "Ruinas de Khar-Tan",
    "Puentecillo Roto",
    "Molino Viejo",
    "Cueva del Eco",
    "Campo de Piedras",
    "Sendero Helado",
    "Claro de las Luciagas",
    "Pantano Putrefacto",
    "Altar Musgoso",
    "Minas de Rodh",
    "Encinar Torcido",
    "Fuente de Cristal",
];

/// Descripciones de sala; `{lugar}` se sustituye por el nombre.
pub(super) const DESCRIPTIONS: [&str; 10] = [
    "Un viento sucio arrastra hojas secas por los restos de {lugar}.",
    "{lugar} guarda un silencio que parece fingido.",
    "Los antiguos pilares de {lugar} crujen sin causa aparente.",
    "Huele a humedad y a algo que preferirías no nombrar. Esto es {lugar}.",
    "Un cartel torcido marca la entrada a {lugar}. Nadie lo repintó en años.",
    "{lugar} se extiende ante ti, indemne e indiferente.",
    "Huellas recientes delatan a más de uno por {lugar}. Las tuyas aún no.",
    "Campanas lejanas, polvo y el eco hueco de {lugar}.",
    "{lugar}: ni los mapas ni las memorias se atreven a detallarla.",
    "Todo en {lugar} parece un poco más viejo de lo que debería.",
];

/// Ítems que se dispersan por el mapa (nombre, descripción, valor).
pub(super) const ITEMS: [(&str, &str, u32); 8] = [
    (
        "poción burbujeante",
        "Un frasco con un líquido que burbuja solo. Sabrá a lo que salga.",
        25,
    ),
    (
        "daga chamarrada",
        "Hoja corto-ancha con muescas. Hubo un herrero mejor.",
        30,
    ),
    (
        "anillo abollado",
        "Un aro de metal blandido demasiadas veces. Sigue valiendo algo.",
        40,
    ),
    (
        "amuleto de hueso",
        "Cuentas que supuestamente alejan las pesadillas… o solo atraen mosquitos.",
        15,
    ),
    (
        "frasco de tinta élfica",
        "Tinta que brilla en la penumbra. Alguien pagó caro por ella.",
        60,
    ),
    (
        "cueca marchita",
        "Una hierba amarga. Según los libros, cura; según los Cuerpos, sapo.",
        10,
    ),
    (
        "monedas de plata",
        "Un puñado de plata acuñada en un reino que ya no recuerda su nombre.",
        35,
    ),
    (
        "libro de himnos",
        "Himnos a dioses menores. Las páginas están escritas con letra temblorosa.",
        20,
    ),
];

/// Nombres de los PNJ amistosos.
pub(super) const PNJ_NAMES: [&str; 8] = [
    "Barto el tabernero",
    "Mira la hierbera",
    "Tomás el herrero",
    "la Vieja Sana",
    "Grem el bogey",
    "Lía la tejedora",
    "Anselmo el ciego",
    "Petra la cazadora",
];

/// Personalidades para la IA: entran en el prompt del modelo.
pub(super) const PERSONALITIES: [&str; 10] = [
    "entrón y contador de chistes",
    "taciturno y desconfiado",
    "misterioso y profético",
    "agridulce y quejumbroso",
    "optimista a toda prueba",
    "cobarde, pero valiente cuando importa",
    "vanidoso y fanfarrón",
    "sabio y distraído",
    "malhumorado, pero de corazón de oro",
    "cocinero orgulloso de sus guisos",
];

/// Saludos de los PNJ; `{reino}`, `{tesoro}` y `{guardian}` se sustituyen.
pub(super) const GREETINGS: [&str; 8] = [
    "«Cuidado con {guardian}: custodia {tesoro} en una sala del {reino}. \
     No todos los tesoros quieren ser encontrados.»",
    "«Hablas con un simple habitante del {reino} y aun así pareces \
     importante. Me agrada eso.»",
    "«{tesoro}… sí, lo he oído nombrar en todas las tabernas. Dicen que \
     {guardian} no negocia.»",
    "«Poca cosa nueva bajo el sol del {reino}. Pregunta y verás.»",
    "«Si vas a buscar {tesoro}, lleva algo más que valor: lleva cabeza.»",
    "«Dice la gente que el {reino} está tranquilo. La gente dice muchas \
     tonterías.»",
    "«Yo solo vivo aquí. Los que buscan glorias mueren lejos; los que \
     buscan tesoros, un poco más cerca.»",
    "«{guardian} se dejó ver por el último camino. Yo no iría a \
     saludarlo, si yo fuera tú.»",
];

/// Nombres de las criaturas hostiles.
pub(super) const ENEMY_NAMES: [&str; 6] = [
    "Trasgo",
    "Lobo sombrío",
    "Bandido enmascarado",
    "Araña gigante",
    "Esqueleto errante",
    "Gnoll carroñero",
];

/// Sabores de las criaturas hostiles.
pub(super) const ENEMY_FLAVORS: [&str; 6] = [
    "Huele a podrido",
    "Los ojos brillan con demasiada intención",
    "Chasquea los dientes entre sombra y sombra",
    "Gime en una lengua que nadie debería recordar",
    "Se arrastra hacia ti sin prisa",
    "Tiene las manos manchadas de tierra reciente",
];
