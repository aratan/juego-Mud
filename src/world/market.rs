//! Mercado: ofertas pendientes entre aventureros.
//!
//! El objeto queda en depósito (fuera del inventario del vendedor) hasta
//! que el comprador acepta o rechaza. Así nadie puede vender dos veces lo
//! mismo ni perderlo por el camino. Las ofertas viven en memoria: son un
//! acuerdo entre sesiones conectadas y se cancelan al desconectar.

use super::Item;
use crate::util::normalize;

/// Una oferta en espera de respuesta.
#[derive(Debug, Clone)]
pub struct Offer {
    pub id: u64,
    pub seller: String,
    pub buyer: String,
    pub item: Item,
    pub price: u32,
}

/// Ofertas pendientes del reino.
#[derive(Debug, Default)]
pub struct Market {
    offers: Vec<Offer>,
    next_id: u64,
}

impl Market {
    /// Publica una oferta y devuelve su número.
    pub fn offer(&mut self, seller: &str, buyer: &str, item: Item, price: u32) -> u64 {
        self.next_id += 1;
        self.offers.push(Offer {
            id: self.next_id,
            seller: seller.to_string(),
            buyer: buyer.to_string(),
            item,
            price,
        });
        self.next_id
    }

    pub fn find(&self, id: u64) -> Option<&Offer> {
        self.offers.iter().find(|o| o.id == id)
    }

    /// Retira una oferta del mercado (aceptada, rechazada o cancelada).
    pub fn take(&mut self, id: u64) -> Option<Offer> {
        let idx = self.offers.iter().position(|o| o.id == id)?;
        Some(self.offers.remove(idx))
    }

    /// Ofertas que esperan respuesta de este comprador.
    pub fn for_buyer(&self, buyer: &str) -> Vec<Offer> {
        let who = normalize(buyer);
        self.offers
            .iter()
            .filter(|o| normalize(&o.buyer) == who)
            .cloned()
            .collect()
    }

    /// Ofertas publicadas por este vendedor.
    pub fn by_seller(&self, seller: &str) -> Vec<Offer> {
        let who = normalize(seller);
        self.offers
            .iter()
            .filter(|o| normalize(&o.seller) == who)
            .cloned()
            .collect()
    }

    /// Cancela todas las ofertas de un vendedor y las devuelve para que
    /// sus objetos vuelvan a su inventario.
    pub fn cancel_seller(&mut self, seller: &str) -> Vec<Offer> {
        let who = normalize(seller);
        let mut canceled = Vec::new();
        let mut kept = Vec::with_capacity(self.offers.len());
        for offer in self.offers.drain(..) {
            if normalize(&offer.seller) == who {
                canceled.push(offer);
            } else {
                kept.push(offer);
            }
        }
        self.offers = kept;
        canceled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str) -> Item {
        Item::new(name, "Prueba.", 10)
    }

    #[test]
    fn las_ofertas_se_encuentran_por_numero_y_nombre() {
        let mut market = Market::default();
        let id = market.offer("Ana", "Begoña", item("poción"), 20);
        assert_eq!(id, 1);
        assert_eq!(market.find(id).unwrap().price, 20);
        assert_eq!(market.for_buyer("begona").len(), 1);
        assert_eq!(market.by_seller("Ana").len(), 1);
        assert!(market.for_buyer("Bob").is_empty());
    }

    #[test]
    fn aceptar_o_rechazar_retira_la_oferta() {
        let mut market = Market::default();
        let id = market.offer("Ana", "Bob", item("poción"), 20);
        assert!(market.take(id).is_some());
        assert!(market.find(id).is_none());
        assert!(market.take(id).is_none());
    }

    #[test]
    fn cancelar_devuelve_los_objetos_del_vendedor() {
        let mut market = Market::default();
        market.offer("Ana", "Bob", item("poción"), 20);
        market.offer("Ana", "Ciro", item("elixir"), 40);
        market.offer("Bob", "Ana", item("bomba"), 15);

        let canceled = market.cancel_seller("ANA");
        assert_eq!(canceled.len(), 2);
        assert_eq!(market.for_buyer("Ana").len(), 1);
        assert!(canceled.iter().any(|o| o.item.name == "elixir"));
    }
}
