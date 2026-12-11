//! Pruebas del selector: filtro, selección y lista vacía.

use super::*;

fn peer(kingdom: &str, players: u32, relay: &str) -> Peer {
    Peer {
        kingdom: kingdom.into(),
        addr: format!("10.0.0.{players}:2323"),
        seed: 1,
        players,
        relay: relay.into(),
        free: 0,
        locked: false,
    }
}

#[test]
fn filtra_por_texto_y_minimo_de_jugadores() {
    let mut menu = Menu::new(
        vec![peer("Eldoria", 1, ""), peer("Ferroluz", 3, "")],
        String::new(),
    );
    assert_eq!(menu.visible(), vec![0, 1]);
    for c in "ferro".chars() {
        menu.push_filter(c);
    }
    assert_eq!(menu.visible(), vec![1]);
    assert_eq!(
        menu.selected_peer().map(|p| p.kingdom),
        Some("Ferroluz".into())
    );

    menu.clear_filter();
    for c in "3+".chars() {
        menu.push_filter(c);
    }
    assert_eq!(menu.visible(), vec![1]);
}

#[test]
fn sin_coincidencias_no_hay_seleccion() {
    let mut menu = Menu::new(vec![peer("Eldoria", 1, "")], String::new());
    for c in "9+".chars() {
        menu.push_filter(c);
    }
    assert!(menu.visible().is_empty());
    assert!(menu.selected_peer().is_none());
}
