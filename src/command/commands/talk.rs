//! Comando: hablar con los PNJ de la sala.
//!
//! Si hay servidor de IA disponible, la respuesta la genera el modelo
//! con la personalidad del PNJ y el contexto (hora, clima, historia).
//! Si no, se recurre a una plantilla ambiental.

use crate::ai;
use crate::command::{Command, Context, Outcome};
use crate::ui;
use crate::util::normalize;

pub struct Talk;

impl Command for Talk {
    fn name(&self) -> &str {
        "hablar"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["parlar", "talk", "saludar"]
    }

    fn description(&self) -> &str {
        "Habla con una criatura de la sala (IA local si hay servidor)"
    }

    fn usage(&self) -> &str {
        "<persona> [mensaje]"
    }

    fn execute(&self, ctx: &mut Context<'_>, args: &[String]) -> Outcome {
        if args.is_empty() {
            ui::error("¿A quién quieres hablar? Uso: hablar <persona> [mensaje]");
            return Outcome::Continue;
        }
        let room_id = ctx.player.room.clone();
        let mobs = ctx.world.mobs_in(&room_id);

        // Empareja primero el nombre (lo más largo posible) y deja el
        // resto como mensaje: «hablar grem el bogey hola» → PNJ
        // «Grem el bogey» + mensaje «hola».
        let mut matched: Option<(usize, String)> = None;
        for k in (1..=args.len()).rev() {
            let name_query = args[..k].join(" ");
            let needle = normalize(&name_query);
            if let Some(idx) = mobs
                .iter()
                .position(|m| normalize(&m.name).contains(&needle))
            {
                matched = Some((idx, args[k..].join(" ")));
                break;
            }
        }

        let (msg_start, query) = match matched {
            Some((idx, msg)) => (idx, msg),
            None => {
                ui::error(&format!(
                    "No hay nadie a quien llamar «{}» aquí.",
                    args.join(" ")
                ));
                return Outcome::Continue;
            }
        };
        let mob = &mobs[msg_start];
        if !mob.hostile {
            ui::highlight(&mob.name);
            // Cuenta para las misiones que piden escuchar a alguien.
            ctx.player.quests.note_talk(&mob.name);
            // Respuesta de la IA; si no hay servidor, plantilla local.
            let reply = match ctx.ai {
                Some(client) => ai::npc_reply(client, mob, ctx.world, ctx.player, &query),
                None => Err("sin servidor de IA".into()),
            };
            match reply {
                Ok(text) => ui::text(&text),
                Err(e) => {
                    ui::dim(&format!(
                        "(la IA local no responde: {} — usa plantillas)",
                        e.chars().take(60).collect::<String>()
                    ));
                    ui::text(&ai::offline_reply(ctx.rng, mob, ctx.world));
                }
            }
        } else {
            ui::notice(&format!(
                "{} responde con gruñidos amenazantes. ¡Mejor saca el acero!",
                mob.name
            ));
        }
        Outcome::Continue
    }
}
