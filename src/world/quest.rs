//! Misiones: una cadena principal y varias secundarias.
//!
//! No hay guion cerrado: cada paso es una condición sobre el estado del
//! mundo y del jugador (hablar, derrotar, llevar algo), así que el mundo
//! sigue siendo abierto y se puede completar en cualquier orden.
//!
//! El progreso vive en el jugador; las condiciones se evalúan tras cada
//! comando desde `command::run`, que es el camino común de la TUI y de
//! los clientes TCP.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::{Item, World};

/// Tipo de misión, para darle más peso a la principal en la interfaz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Main,
    Side,
}

/// Qué hay que hacer para superar un paso.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Goal {
    /// Hablar con ese PNJ (nombre exacto).
    Talk(String),
    /// Derrotar al guardián del tesoro.
    SlayGuardian,
    /// Llevar ese objeto en el inventario.
    Hold(String),
    /// Acumular ese número de bajas.
    Kills(u32),
}

impl Goal {
    /// Texto del objetivo para el diario.
    pub fn text(&self) -> String {
        match self {
            Goal::Talk(name) => format!("Habla con {name}"),
            Goal::SlayGuardian => "Derrota al guardián del tesoro".to_string(),
            Goal::Hold(name) => format!("Consigue {name}"),
            Goal::Kills(n) => format!("Derrota {n} criaturas"),
        }
    }

    fn met(&self, world: &World, kills: u32, inventory: &[Item], talked: &HashSet<String>) -> bool {
        match self {
            Goal::Talk(name) => talked.contains(name),
            Goal::SlayGuardian => !world.has_mob(&world.story.guardian),
            Goal::Hold(name) => inventory.iter().any(|i| &i.name == name),
            Goal::Kills(n) => kills >= *n,
        }
    }
}

/// Una misión con sus pasos, en orden.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Quest {
    pub kind: Kind,
    pub title: String,
    steps: Vec<Goal>,
    stage: usize,
    pub done: bool,
    reward: Option<Item>,
}

impl Quest {
    fn new(kind: Kind, title: String, steps: Vec<Goal>, reward: Option<Item>) -> Self {
        Quest {
            kind,
            title,
            steps,
            stage: 0,
            done: false,
            reward,
        }
    }

    /// Objetivo actual, si la misión sigue abierta.
    pub fn objective(&self) -> Option<&Goal> {
        self.steps.get(self.stage)
    }

    /// Avanza los pasos que ya estén cumplidos y dice si terminó ahora.
    fn advance(
        &mut self,
        world: &World,
        kills: u32,
        inventory: &[Item],
        talked: &HashSet<String>,
    ) -> bool {
        if self.done {
            return false;
        }
        while self
            .steps
            .get(self.stage)
            .is_some_and(|goal| goal.met(world, kills, inventory, talked))
        {
            self.stage += 1;
        }
        if self.stage < self.steps.len() {
            return false;
        }
        self.done = true;
        true
    }
}

/// Misión recién completada y su recompensa (se entrega una sola vez).
pub struct Completed {
    pub title: String,
    pub reward: Option<Item>,
}

/// Fila del diario, sin formato: cada interfaz decide cómo pintarla.
pub struct Entry<'a> {
    pub kind: Kind,
    pub title: &'a str,
    pub done: bool,
    pub objective: Option<String>,
    /// Cada paso con su texto y si ya está cumplido.
    pub steps: Vec<(String, bool)>,
}

/// Diario de misiones del jugador.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct QuestLog {
    quests: Vec<Quest>,
    /// PNJ con los que ya se ha hablado (una conversación cuenta).
    talked: HashSet<String>,
}

impl QuestLog {
    /// Crea la aventura principal y las secundarias para este mundo.
    pub fn start(&mut self, world: &World) {
        if !self.quests.is_empty() {
            return;
        }
        let treasure = world.story.treasure.clone();
        let mut steps = Vec::new();
        // El primer PNJ vive siempre en la plaza de partida.
        if let Some(guide) = world
            .mobs_in(world.start())
            .into_iter()
            .find(|m| !m.hostile)
        {
            steps.push(Goal::Talk(guide.name));
        }
        steps.push(Goal::SlayGuardian);
        steps.push(Goal::Hold(treasure.clone()));

        self.quests.push(Quest::new(
            Kind::Main,
            format!("Recupera {treasure}"),
            steps,
            None,
        ));
        self.quests.push(Quest::new(
            Kind::Side,
            "Cazador del reino".to_string(),
            vec![Goal::Kills(3)],
            Some(Item::with_bonus(
                "bálsamo de campaña",
                "Huele a resina y tabaco. Cierra heridas de verdad.",
                35,
                crate::contracts::ItemBonus::HealHp(8),
            )),
        ));
        self.quests.push(Quest::new(
            Kind::Side,
            "El colmillo del guardián".to_string(),
            vec![Goal::Hold("colmillo del guardián".to_string())],
            Some(Item::with_bonus(
                "elixir de furia",
                "Regalo de un cazador que ya no lo necesita.",
                60,
                crate::contracts::ItemBonus::Strength(2),
            )),
        ));
    }

    /// Anota una conversación con un PNJ.
    pub fn note_talk(&mut self, name: &str) {
        self.talked.insert(name.to_string());
    }

    /// Evalúa todas las misiones y devuelve las que se acaban de cerrar.
    pub fn update(&mut self, world: &World, kills: u32, inventory: &[Item]) -> Vec<Completed> {
        if self.quests.is_empty() {
            self.start(world);
        }
        let mut completed = Vec::new();
        for quest in &mut self.quests {
            if quest.advance(world, kills, inventory, &self.talked) {
                completed.push(Completed {
                    title: quest.title.clone(),
                    reward: quest.reward.clone(),
                });
            }
        }
        completed
    }

    /// Objetivo activo de la aventura principal, para el panel de estado.
    pub fn main_objective(&self) -> Option<String> {
        self.quests
            .iter()
            .find(|q| q.kind == Kind::Main && !q.done)
            .and_then(|q| q.objective().map(Goal::text))
    }

    /// Filas del diario: principal primero y luego las secundarias.
    pub fn entries(&self) -> Vec<Entry<'_>> {
        self.quests
            .iter()
            .map(|q| Entry {
                kind: q.kind,
                title: &q.title,
                done: q.done,
                objective: q.objective().map(Goal::text),
                steps: q
                    .steps
                    .iter()
                    .enumerate()
                    .map(|(i, goal)| (goal.text(), i < q.stage))
                    .collect(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
