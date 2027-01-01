use crate::card::{Card, Rank, Suit};
use rand::{Rng, RngExt};

pub struct Deck {
    cards: [Card; 52],
    len: usize,
}

impl Default for Deck {
    fn default() -> Self {
        let mut cards: [Card; 52] = [Card::new(Rank::Two, Suit::Spade); 52];
        for rank in Rank::ALL {
            for suit in Suit::ALL {
                let card = Card::new(rank, suit);
                cards[card.index() as usize] = card;
            }
        }
        Self { cards, len: 52 }
    }
}

impl Deck {
    pub fn remove(&mut self, card: Card) -> bool {
        if let Some(index) = self.cards[..self.len].iter().position(|&c| c == card) {
            self.len -= 1;
            self.cards.swap(index, self.len);
            return true;
        }
        false
    }
    
    pub fn remove_mask(&mut self, dead_mask: u64) {
        let mut index = 0;
        while index < self.len {
            if dead_mask & (1 << self.cards[index].index()) != 0 {
                self.len -= 1;   
                self.cards.swap(index, self.len)
            } else {
                index += 1;
            }
        } 
    }

    pub fn draw_n<R: Rng>(&mut self, n: usize, rng: &mut R) -> &[Card] {
        for _ in 0..n {
            let random_index = rng.random_range(..self.len);
            self.cards.swap(random_index, self.len - 1);
            self.len -= 1;
        }
        &self.cards[self.len..self.len+n]
    }

    pub fn reset_len(&mut self, len: usize) {
        self.len = len;
    }

}

#[cfg(test)]
mod tests {
    use rand::{rng};
    use super::*;

    #[test]
    fn test_init() {
        let deck = Deck::default();
        assert_eq!(deck.len, 52);
    }

    #[test]
    fn test_remove_draw_reset() {
        let mut deck = Deck::default();
        deck.remove("As".parse::<Card>().unwrap()); 
        deck.remove("Ks".parse::<Card>().unwrap());
        assert_eq!(deck.len, 50);
        
        let draw = deck.draw_n(50, &mut rng());
        assert_eq!(draw.len(), 50);
        assert!(!draw.contains(&"As".parse::<Card>().unwrap()));
        assert!(!draw.contains(&"Ks".parse::<Card>().unwrap()));
        assert!(draw.contains(&"2s".parse::<Card>().unwrap()));

        deck.reset_len(50);
        assert_eq!(deck.len, 50);
    }
}

