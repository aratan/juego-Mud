//! Presencia del jugador local en el reino compartido.
//!
//! Con el portal abierto, la TUI juega como cliente de otra simulación y
//! aquí solo se vuelca su chat; el mundo y el estado vienen de la foto
//! remota. Sin portal no hay presencia local: se juega en solitario.

use crate::ui;
use crate::world::lock;

use super::Game;

impl Game {
    /// ¿Está el aventurero local en el reino compartido?
    pub fn online(&self) -> bool {
        self.online
    }

    /// Recoge solo oro e inventario (los pagos se ven al momento).
    fn apply_goods(&mut self) {
        let mut world = lock(&self.world);
        world.social.apply_goods(&mut self.player);
    }

    /// Recoge lo que otros le hayan dado, cobrado o golpeado.
    pub(super) fn apply_presence(&mut self) {
        let mut world = lock(&self.world);
        world.social.apply(&mut self.player);
    }

    /// Sale del reino (muerte, victoria, salida o cierre del juego).
    pub(super) fn leave_realm(&mut self) {
        self.online = false;
        self.remote = None;
        let mut world = lock(&self.world);
        world.social.leave(&self.player.name);
    }

    /// Avisa en la crónica de quién hay en la sala: al entrar, al llegar
    /// alguien nuevo y al marcharse. Se llama en cada vuelta de la TUI.
    pub fn announce_company(&mut self) {
        let (room, names, threats) = {
            let world = lock(&self.world);
            let mut names: Vec<String> = world
                .social
                .in_room(&self.player.room, &self.player.name)
                .into_iter()
                .map(|p| p.name)
                .collect();
            names.sort();
            // Quienes ya me golpearon antes: su entrada se resalta.
            let threats = world
                .social
                .presence(&self.player.name)
                .map(|p| p.attackers.clone())
                .unwrap_or_default();
            (self.player.room.clone(), names, threats)
        };

        // Sala nueva (o primera comprobación): se presenta la compañía.
        if self.company_room != room {
            self.company_room = room;
            self.company = names;
            match self.company.as_slice() {
                [] => {}
                [only] => ui::notice(&format!("◉ {only} está aquí contigo.")),
                many => ui::notice(&format!(
                    "◉ Hay {} aventureros aquí contigo: {}.",
                    many.len(),
                    many.join(", ")
                )),
            }
            return;
        }

        let (arrived, left) = company_changes(&self.company, &names);
        for name in arrived {
            if already_attacked(&threats, &name) {
                ui::threat(&format!("◉ {name} entra en la sala. Ya te atacó antes."));
            } else {
                ui::notice(&format!("◉ {name} entra en la sala."));
            }
        }
        for name in left {
            ui::dim(&format!("{name} sale de la sala."));
        }
        self.company = names;
    }

    /// Vuelca a la crónica el chat nuevo de la sala, los gritos y los
    /// privados dirigidos al aventurero local.
    pub fn poll_social(&mut self) {
        // Con el portal conectado, la crónica la manda la otra simulación.
        if self.online {
            self.poll_remote();
            return;
        }
        // Pagos y regalos se ven al instante; el daño sigue esperando al
        // turno del jugador.
        self.apply_goods();
        self.announce_company();
        self.announce_nearby();
        let (fresh, room) = {
            let world = lock(&self.world);
            (world.social.since(self.last_chat), self.player.room.clone())
        };

        for message in fresh {
            self.last_chat = message.id;
            if message.author.eq_ignore_ascii_case(&self.player.name) {
                continue;
            }
            let relevant = match &message.to {
                Some(to) => to.eq_ignore_ascii_case(&self.player.name),
                None => message.room.is_empty() || message.room == room,
            };
            if !relevant {
                continue;
            }
            // Avisos del reino (entradas, salidas, mercado): sin etiqueta
            // de grito, que despista.
            if message.author.eq_ignore_ascii_case("reino") {
                ui::dim(&message.text);
                continue;
            }
            match (&message.to, message.room.is_empty()) {
                (Some(_), _) => {
                    ui::notice(&format!("[privado] {}: {}", message.author, message.text))
                }
                (None, true) => {
                    ui::notice(&format!("[grito] {}: {}", message.author, message.text))
                }
                (None, false) => ui::text(&format!("{}: {}", message.author, message.text)),
            }
        }
    }
}

/// ¿`name` está entre quienes ya te golpearon?
fn already_attacked(attackers: &[String], name: &str) -> bool {
    attackers.iter().any(|a| a.eq_ignore_ascii_case(name))
}

/// Quiénes llegan y quiénes se van entre dos listas de nombres.
fn company_changes(old: &[String], new: &[String]) -> (Vec<String>, Vec<String>) {
    let arrived = new
        .iter()
        .filter(|name| !old.iter().any(|o| o.eq_ignore_ascii_case(name)))
        .cloned()
        .collect();
    let left = old
        .iter()
        .filter(|name| !new.iter().any(|n| n.eq_ignore_ascii_case(name)))
        .cloned()
        .collect();
    (arrived, left)
}

impl Drop for Game {
    fn drop(&mut self) {
        // Al cerrar la partida deja de estar en el reino.
        self.leave_realm();
        if let Some(stop) = self.sim_stop.take() {
            let _ = stop.send(());
        }
        if let Some(handle) = self.sim_handle.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{already_attacked, company_changes};

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn detecta_quien_llega_y_quien_se_va() {
        let old = names(&["Ana", "Bob"]);
        let new = names(&["Bob", "Ciro"]);
        let (arrived, left) = company_changes(&old, &new);
        assert_eq!(arrived, names(&["Ciro"]));
        assert_eq!(left, names(&["Ana"]));
    }

    #[test]
    fn sin_cambios_no_avisa_de_nada() {
        let list = names(&["Ana"]);
        let (arrived, left) = company_changes(&list, &list);
        assert!(arrived.is_empty() && left.is_empty());
    }

    #[test]
    fn reconoce_a_quien_ya_te_ataco_sin_mayusculas() {
        let attackers = vec!["Ana".to_string()];
        assert!(already_attacked(&attackers, "ana"));
        assert!(!already_attacked(&attackers, "Zoe"));
        assert!(!already_attacked(&[], "Ana"));
    }

    #[test]
    fn el_nombre_se_compara_sin_mayusculas() {
        let (arrived, left) = company_changes(&names(&["Ana"]), &names(&["ana"]));
        assert!(arrived.is_empty() && left.is_empty());
    }
}
