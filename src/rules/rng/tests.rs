use super::*;

#[test]
fn matches_the_splitmix64_reference_sequence() {
    let mut rng = Rng::new(Seed(1234567));
    let expected = [
        6457827717110365317,
        3203168211198807973,
        9817491932198370423,
        4593380528125082431,
        16408922859458223821,
    ];
    for value in expected {
        assert_eq!(rng.next_u64(), value);
    }
}

#[test]
fn below_stays_in_range_and_reaches_every_value() {
    let mut rng = Rng::new(Seed(7));
    let mut seen = [false; 6];
    for _ in 0..1000 {
        let value = rng.below(6);
        assert!(value < 6);
        seen[value as usize] = true;
    }
    assert!(seen.iter().all(|&s| s));
}

#[test]
fn shuffle_is_a_permutation() {
    let mut rng = Rng::new(Seed(42));
    let mut items: Vec<u32> = (0..50).collect();
    rng.shuffle(&mut items);
    let mut sorted = items.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, (0..50).collect::<Vec<_>>());
    assert_ne!(items, sorted);
}

#[test]
fn a_restored_generator_continues_the_same_sequence() {
    let mut rng = Rng::new(Seed(99));
    rng.next_u64();
    let json = serde_json::to_string(&rng).unwrap();
    let mut restored: Rng = serde_json::from_str(&json).unwrap();
    for _ in 0..10 {
        assert_eq!(rng.next_u64(), restored.next_u64());
    }
}

#[test]
fn a_throw_seed_is_the_next_draw() {
    let mut rng = Rng::new(Seed(5));
    let mut reference = rng.clone();
    assert_eq!(
        rng.throw_seed(),
        ThrowSeed {
            value: reference.next_u64()
        }
    );
    assert_eq!(rng, reference);
}
