//! Comando: mirar alrededor de la sala actual.

use crate::command::{Command, Context, Outcome};
use crate::ui;

pub struct Look;

impl Command for Look {
    fn name(&self) -> &str {
        "mirar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["l", "look", "observar"]
    }

    fn description(&self) -> &str {
        "Observa la sala actual"
    }

    fn usage(&self) -> &str {
        ""
    }

    fn execute(&self, ctx: &mut Context<'_>, _args: &[String]) -> Outcome {
        look_around(ctx);
        Outcome::Continue
    }
}

/// Describe la sala actual (nombre, descripción, salidas, ítems y mobs).
/// Se usa también al entrar a una sala nueva.
pub fn look_around(ctx: &mut Context<'_>) {
    let room_id = ctx.player.room.clone();

    // Datos inmutables de la sala (se clonan para evitar conflicto de borrow
    // con el resto del contexto).
    let (name, description, exits) = match ctx.world.room(&room_id) {
        Some(room) => (
            room.name.clone(),
            room.description.clone(),
            room.exits_list()
                .iter()
                .map(|d| d.to_string())
                .collect::<Vec<_>>()
                .join(", "),
        ),
        None => {
            ui::error("La sala actual no existe (¿error del mundo?).");
            return;
        }
    };

    ui::room_title(&name);
    ui::text(&description);

    let mobs = ctx.world.mobs_in(&room_id);
    for mob in &mobs {
        if mob.hostile {
            ui::notice(&format!("¡{} está aquí!", mob.name));
            ui::text(&mob.description);
        } else {
            ui::text(&format!("{} está aquí.", mob.name));
        }
    }

    // Otros aventureros conectados a la misma sala (multijugador TCP).
    let others = ctx.world.social.in_room(&room_id, &ctx.player.name);
    for other in &others {
        ui::text(&format!(
            "{} está aquí ({} · {}/{} PS).",
            other.name,
            other.level,
            other.effective_hp(),
            other.max_hp
        ));
    }

    if !ctx.world.room(&room_id).is_none_or(|r| r.items.is_empty()) {
        let items: Vec<String> = ctx
            .world
            .room(&room_id)
            .unwrap()
            .items
            .iter()
            .map(|i| i.name.clone())
            .collect();
        ui::text(&format!("Ves aquí: {}.", items.join(", ")));
    }

    ui::dim(&format!("Salidas: {}", exits));
}
