const PRIMES: [u32; 13] = [2,3,5,7,11,13,17,19,23,29,31,37,41];

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum Rank {Two,Three,Four,Five,Six,Seven,Eight,Nine,Ten,Jack,Queen,King,Ace}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
#[repr(u8)]
pub enum Suit {Spade,Heart,Clubs,Diamonds}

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
