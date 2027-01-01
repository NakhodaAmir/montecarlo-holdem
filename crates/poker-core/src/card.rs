use std::{fmt::{self, Display}, str::FromStr};

const PRIMES: [u32; 13] = [2,3,5,7,11,13,17,19,23,29,31,37,41];

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum Rank {Two,Three,Four,Five,Six,Seven,Eight,Nine,Ten,Jack,Queen,King,Ace}

impl Rank {
    pub const ALL: [Self; 13] = [
        Rank::Two, Rank::Three, Rank::Four, Rank::Five, Rank::Six, Rank::Seven,
        Rank::Eight, Rank::Nine, Rank::Ten, Rank::Jack, Rank::Queen, Rank::King, Rank::Ace
    ];
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum Suit {Spade,Heart,Clubs,Diamonds}

impl Suit {
    pub const ALL: [Self; 4] = [
        Suit::Spade, Suit::Heart, Suit::Clubs, Suit::Diamonds
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParseCardError {
    InvalidLength,
    InvalidRank(char),
    InvalidSuit(char)
}

impl Display for ParseCardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseCardError::InvalidLength => write!(f, "card must be exactly 2 characters"),
            ParseCardError::InvalidRank(c) => write!(f, "invalid character: '{c}'"),
            ParseCardError::InvalidSuit(c) => write!(f, "invalid suit: '{c}'"),
        }
    }
}

/*
+--------+--------+--------+--------+
|xxxbbbbb|bbbbbbbb|cdhsrrrr|xxpppppp|
+--------+--------+--------+--------+
Bits 16..28 (b)    = Rank bitmask (1 << rank_index; exactly one bit set)
Bits 12..15 (cdhs) = Suit bitmask (Clubs=0x8000, Diamonds=0x4000, Hearts=0x2000, Spades=0x1000)
Bits  8..11 (r)    = Rank index (2=0, 3=1, ..., T=8, J=9, Q=10, K=11, A=12)
Bits  0..5  (p)    = Prime number for rank: [2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41]
*/
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Card(u32); //card struct store 32 bits

impl Card {
    pub const fn new(rank: Rank, suit: Suit) -> Self {
       let rank_index = rank as u32;
       let rank_prime = PRIMES[rank as usize];
       let suit_bitmask = match suit {
           Suit::Spade => 0x8000,
           Suit::Heart => 0x4000,
           Suit::Clubs => 0x2000,
           _ => 0x1000, 
       };
       Self(rank_prime | (rank_index << 8) | suit_bitmask | (1 << (16 + rank_index))) 
    }

    pub const fn raw(&self) -> u32 {
        self.0
    }
    
    // returns the rank of the Card
    pub const fn rank_index(&self) -> u8 {
        ((self.0 >> 8) & 0xf) as u8
    }

    pub const fn rank(&self) -> Rank {
        match self.rank_index() {
            0 => Rank::Two,
            1 => Rank::Three,
            2 => Rank::Four,
            3 => Rank::Five,
            4 => Rank::Six,
            5 => Rank::Seven,
            6 => Rank::Eight,
            7 => Rank::Nine,
            8 => Rank::Ten,
            9 => Rank::Jack,
            10 => Rank::Queen,
            11 => Rank::King,
            _ => Rank::Ace,
        }
    }

    pub const fn suit(&self) -> Suit {
        match self.0 & 0xf000 {
            0x8000 => Suit::Spade,
            0x4000 => Suit::Heart,
            0x2000 => Suit::Clubs,
            _ => Suit::Diamonds
        }
    }
    
    pub const fn prime(&self) -> u32 {
        self.0 & 0x3f
    }
    
    pub const fn rank_bit(&self) -> u32 {
        self.0 >> 16
    }

    pub const fn index(&self) -> u8 {
        self.suit() as u8 * 13 + self.rank_index()
    }

}

impl Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rank = match self.rank() {
            Rank::Two => '2', Rank::Three => '3', Rank::Four => '4',
            Rank::Five => '5', Rank::Six => '6', Rank::Seven => '7',
            Rank::Eight => '8', Rank::Nine => '9', Rank::Ten => 'T',
            Rank::Jack => 'J', Rank::Queen => 'Q', Rank::King => 'K',
            _ => 'A',
        };
        let suit = match self.suit() {
            Suit::Spade => 's', Suit::Heart => 'h',
            Suit::Clubs => 'c', _ => 'd',
        };
        write!(f, "{}{}", rank, suit)
    }
}

impl FromStr for Card {
    type Err = ParseCardError; 

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut chars = s.chars();
        let (Some(rank), Some(suit), None) = (chars.next(), chars.next(), chars.next()) else {
           return Err(ParseCardError::InvalidLength);  
        };
        
        let rank = match rank {
            '2' => Rank::Two, '3' => Rank::Three, '4' => Rank::Four,
            '5' => Rank::Five, '6' => Rank::Six, '7' => Rank::Seven,
            '8' => Rank::Eight, '9' => Rank::Nine, 'T' => Rank::Ten,
            'J' => Rank::Jack, 'Q' => Rank::Queen, 'K' => Rank::King,
            'A' => Rank::Ace, 
            _ => { 
                return Err(ParseCardError::InvalidRank(rank));
            }
        };

        let suit = match suit {
            's' => Suit::Spade, 'h' => Suit::Heart,
            'c' => Suit::Diamonds, 'd' => Suit::Diamonds,
            _ => {
                return Err(ParseCardError::InvalidSuit(suit));
            }
        };
        
        Ok(Card::new(rank, suit))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use super::*;

    #[test]
    fn test_packing() {
        let ace_spades = Card::new(Rank::Ace, Suit::Spade);

        assert_eq!(ace_spades.rank(), Rank::Ace);
        assert_eq!(ace_spades.suit(), Suit::Spade);
        assert_eq!(ace_spades.rank_index(), 12);
        // Prime for Ace is 41 (0x29), rank 12 << 8 (0xC00), Spade (0x8000), rank bit 1 << 28 (0x1000_0000)
        assert_eq!(ace_spades.raw(), 0x1000_8C29);
    }

    #[test]
    fn test_display() {
        let ace_spade = Card::new(Rank::Ace, Suit::Spade);
        assert_eq!("As", ace_spade.to_string())
    }

    #[test]
    fn test_fromstr() {
        let ace_spade = Card::new(Rank::Ace, Suit::Spade);
        assert_eq!("As".parse::<Card>().unwrap(), ace_spade);
        assert_eq!("Th".parse::<Card>().unwrap().rank(), Rank::Ten);
        assert_eq!("Th".parse::<Card>().unwrap().suit(), Suit::Heart);
        if let Err(e) = "1s".parse::<Card>() {
            assert_eq!(e, ParseCardError::InvalidRank('1'));
        }
        if let Err(e) = "Ax".parse::<Card>() { 
            assert_eq!(e, ParseCardError::InvalidSuit('x'))
        }
    }

    #[test]
    fn test_uniqueness() {
        let mut deck: HashSet<u32> = HashSet::with_capacity(52);
        
        for rank in Rank::ALL{
            for suit in Suit::ALL {
                let card = Card::new(rank, suit);
                println!("{}", card);
                assert_eq!(card.rank_index(), card.to_string().parse::<Card>().unwrap().rank_index());
                assert!(!deck.contains(&card.raw()));
                deck.insert(card.raw());
            }
        };
        assert_eq!(deck.len(), 52);
    }
}
