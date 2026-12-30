use poker_core::card::{Card, Rank, Suit};

#[test]
fn test_card_packing() {
    let ace_spades = Card::new(Rank::Ace, Suit::Spade);

    assert_eq!(ace_spades.rank(), Rank::Ace);
    assert_eq!(ace_spades.suit(), Suit::Spade);
    assert_eq!(ace_spades.rank_index(), 12);
    // Prime for Ace is 41 (0x29), rank 12 << 8 (0xC00), Spade (0x8000), rank bit 1 << 28 (0x1000_0000)
    assert_eq!(ace_spades.raw(), 0x1000_8C29);
}
