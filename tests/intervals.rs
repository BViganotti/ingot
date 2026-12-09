//! Interval arithmetic containment properties.

use ingot::math::Interval;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn f(&mut self) -> f64 {
        (self.next() as f64 / u64::MAX as f64) * 200.0 - 100.0
    }
}

#[test]
fn multiplication_contains_all_endpoint_products() {
    let mut rng = Rng(0xabcd_1234_5678_9999);
    for _ in 0..10_000 {
        let a0 = rng.f();
        let a1 = a0 + rng.f().abs() + 0.001;
        let b0 = rng.f();
        let b1 = b0 + rng.f().abs() + 0.001;
        let a = Interval::new(a0, a1);
        let b = Interval::new(b0, b1);
        let p = a.mul(b);
        for x in [a0, a1, (a0 + a1) * 0.5] {
            for y in [b0, b1, (b0 + b1) * 0.5] {
                assert!(p.contains(x * y), "{x} * {y} not in {p}");
            }
        }
    }
}

#[test]
fn addition_subtraction_and_negation_are_conservative() {
    let a = Interval::new(-3.0, 5.0);
    let b = Interval::new(2.0, 7.0);
    assert_eq!(a.add(b), Interval::new(-1.0, 12.0));
    assert_eq!(a.sub(b), Interval::new(-10.0, 3.0));
    assert_eq!(a.neg(), Interval::new(-5.0, 3.0));
    assert!(a.contains_zero());
    assert_eq!(a.width(), 8.0);
    assert_eq!(a.mid(), 1.0);
}

#[test]
fn abs_and_empty_interval() {
    assert_eq!(Interval::new(-4.0, 2.0).abs(), Interval::new(0.0, 4.0));
    assert_eq!(Interval::new(2.0, 4.0).abs(), Interval::new(2.0, 4.0));
    assert_eq!(Interval::new(-4.0, -2.0).abs(), Interval::new(2.0, 4.0));
    assert!(Interval::EMPTY.is_empty());
    assert!(!Interval::EMPTY.contains(0.0));
    assert!(!Interval::point(5.0).contains_zero());
    assert_eq!(Interval::point(2.0).scale(3.0).mid(), 6.0);
}
