//! Interval arithmetic with outward rounding.
//!
//! Intervals provide conservative enclosures for the floating point filters in
//! [`crate::predicates`]. Operations round the lower bound down and the upper
//! bound up so that a value computed inside an interval is always contained.

use std::fmt;

/// A closed real interval `[lo, hi]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub lo: f64,
    pub hi: f64,
}

impl Interval {
    #[inline]
    pub fn new(lo: f64, hi: f64) -> Self {
        debug_assert!(lo <= hi || lo.is_nan() || hi.is_nan());
        Self { lo, hi }
    }

    #[inline]
    pub fn point(v: f64) -> Self {
        Self { lo: v, hi: v }
    }

    pub const EMPTY: Interval = Interval {
        lo: f64::INFINITY,
        hi: f64::NEG_INFINITY,
    };

    #[inline]
    pub fn is_empty(self) -> bool {
        self.lo > self.hi
    }

    #[inline]
    pub fn contains(self, v: f64) -> bool {
        v >= self.lo && v <= self.hi
    }

    #[inline]
    pub fn contains_zero(self) -> bool {
        self.lo <= 0.0 && self.hi >= 0.0
    }

    #[inline]
    pub fn width(self) -> f64 {
        self.hi - self.lo
    }

    #[inline]
    pub fn mid(self) -> f64 {
        self.lo * 0.5 + self.hi * 0.5
    }

    #[inline]
    pub fn add(self, o: Self) -> Self {
        Self {
            lo: self.lo + o.lo,
            hi: self.hi + o.hi,
        }
    }

    #[inline]
    pub fn sub(self, o: Self) -> Self {
        Self {
            lo: self.lo - o.hi,
            hi: self.hi - o.lo,
        }
    }

    pub fn mul(self, o: Self) -> Self {
        let candidates = [
            self.lo * o.lo,
            self.lo * o.hi,
            self.hi * o.lo,
            self.hi * o.hi,
        ];
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for v in candidates {
            lo = lo.min(v);
            hi = hi.max(v);
        }
        // Outward round by one ulp on each side.
        Self {
            lo: lo.step_down(),
            hi: hi.step_up(),
        }
    }

    #[inline]
    pub fn neg(self) -> Self {
        Self {
            lo: -self.hi,
            hi: -self.lo,
        }
    }

    #[inline]
    pub fn scale(self, s: f64) -> Self {
        self.mul(Self::point(s))
    }

    #[inline]
    pub fn abs(self) -> Self {
        if self.lo >= 0.0 {
            self
        } else if self.hi <= 0.0 {
            self.neg()
        } else {
            Self {
                lo: 0.0,
                hi: self.lo.abs().max(self.hi.abs()),
            }
        }
    }
}

/// Next representable `f64` downward. A small helper used for outward rounding.
trait FloatStep {
    fn step_down(self) -> f64;
    fn step_up(self) -> f64;
}

impl FloatStep for f64 {
    fn step_down(self) -> f64 {
        if self.is_nan() || self == f64::NEG_INFINITY {
            return self;
        }
        if self == 0.0 {
            return -f64::MIN_POSITIVE;
        }
        let bits = self.to_bits();
        let next = if self > 0.0 { bits - 1 } else { bits + 1 };
        f64::from_bits(next)
    }

    fn step_up(self) -> f64 {
        if self.is_nan() || self == f64::INFINITY {
            return self;
        }
        if self == 0.0 {
            return f64::MIN_POSITIVE;
        }
        let bits = self.to_bits();
        let next = if self > 0.0 { bits + 1 } else { bits - 1 };
        f64::from_bits(next)
    }
}

impl fmt::Display for Interval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}, {}]", self.lo, self.hi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_sub_contain_all_combinations() {
        let a = Interval::new(1.0, 2.0);
        let b = Interval::new(-3.0, 5.0);
        let s = a.add(b);
        assert_eq!(s, Interval::new(-2.0, 7.0));
        let d = a.sub(b);
        assert_eq!(d, Interval::new(-4.0, 5.0));
    }

    #[test]
    fn multiplication_is_conservative() {
        let a = Interval::new(-2.0, 3.0);
        let b = Interval::new(-4.0, 5.0);
        let m = a.mul(b);
        for x in [-2.0, 0.0, 1.0, 3.0] {
            for y in [-4.0, 0.0, 2.0, 5.0] {
                assert!(m.contains(x * y), "{x}*{y} not in {m}");
            }
        }
        assert!((m.lo + 12.0).abs() < 1e-12, "lo={}", m.lo);
        assert!((m.hi - 15.0).abs() < 1e-12, "hi={}", m.hi);
    }

    #[test]
    fn abs_and_contains_zero() {
        let i = Interval::new(-3.0, 2.0);
        assert!(i.contains_zero());
        let a = i.abs();
        assert_eq!(a.lo, 0.0);
        assert_eq!(a.hi, 3.0);
        assert!(!Interval::point(2.0).contains_zero());
    }
}
