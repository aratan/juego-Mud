//! Pruebas del estado social del reino.

use super::*;

#[test]
fn la_presencia_refleja_y_devuelve_el_estado() {
    let mut social = Social::default();
    let mut ana = Player::new("Ana", "sala_1");
    social.sync(&ana);
    assert!(social.online("ANA"));
    assert_eq!(social.presence("ana").unwrap().gold, ana.gold());

    // Otro aventurero le deja un objeto y le paga en el espejo.
    {
        let presence = social.presence_mut("Ana").unwrap();
        presence.inventory.push(Item::new("poción", "Cura.", 25));
        presence.gold = 200;
    }
    social.apply(&mut ana);
    assert_eq!(ana.inventory.len(), 1);
    assert_eq!(ana.gold(), 200);
}

#[test]
fn los_bienes_llegan_al_instante_pero_el_dano_no() {
    let mut social = Social::default();
    let mut ana = Player::new("Ana", "plaza");
    social.sync(&ana);
    {
        let presence = social.presence_mut("Ana").unwrap();
        presence.gold = 300;
        presence.inventory.push(Item::new("poción", "Cura.", 25));
        presence.pending = 5;
    }

    social.apply_goods(&mut ana);
    assert_eq!(ana.gold(), 300, "el pago se ve al instante");
    assert_eq!(ana.inventory.len(), 1);
    assert_eq!(ana.hp(), 30, "el daño espera al turno");
}

#[test]
fn el_dano_pendiente_llega_al_siguiente_turno() {
    let mut social = Social::default();
    let mut ana = Player::new("Ana", "plaza");
    social.sync(&ana);

    {
        let presence = social.presence_mut("Ana").unwrap();
        presence.pending = 8;
    }
    let bob = social.presence("Ana").unwrap();
    assert_eq!(bob.effective_hp(), 22);

    social.apply(&mut ana);
    assert_eq!(ana.hp(), 22);
    let after = social.presence("Ana").unwrap();
    assert_eq!(after.pending, 0);
    assert_eq!(after.effective_hp(), 22);
}

#[test]
fn encuentra_aventureros_sin_tildes_y_solo_en_la_sala() {
    let mut social = Social::default();
    social.sync(&Player::new("Begoña", "plaza"));
    social.sync(&Player::new("Ana", "plaza"));
    social.sync(&Player::new("Ciro", "bosque"));

    assert_eq!(
        social.find_in_room("plaza", "begona", "Ana").as_deref(),
        Some("Begoña")
    );
    assert_eq!(social.find_in_room("plaza", "ciro", "Ana"), None);
    assert_eq!(social.in_room("plaza", "Ana").len(), 1);
}

#[test]
fn el_chat_conserva_orden_y_destinatarios() {
    let mut social = Social::default();
    social.say("Ana", "plaza", "hola", None);
    social.say("Ana", "plaza", "para ti", Some("Bob".into()));
    let messages = social.since(0);
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[0].id, 1);
    assert_eq!(messages[1].to.as_deref(), Some("Bob"));
    assert_eq!(social.since(2).len(), 0);
}

#[test]
fn cada_mensaje_se_reparte_una_sola_vez() {
    let mut social = Social::default();
    social.say("Ana", "plaza", "hola", None);
    assert_eq!(social.take_chat().len(), 1);
    assert!(social.take_chat().is_empty(), "no se repite");
    social.record_trade("Ana", "Bob", "poción", 10);
    assert_eq!(social.take_trades().len(), 1);
    assert!(social.take_trades().is_empty());
}

#[test]
fn los_tratos_se_anotan_con_su_precio() {
    let mut social = Social::default();
    social.record_trade("Ana", "Bob", "poción", 30);
    let trades = social.take_trades();
    assert_eq!(trades.len(), 1);
    assert_eq!(trades[0].price, 30);
    assert_eq!(trades[0].buyer, "Bob");
}
