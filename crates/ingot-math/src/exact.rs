//! Exact fallback arithmetic for geometric predicates.
//!
//! Floating point determinants can be catastrophically cancelled. When the
//! static error filter in [`crate::predicates`] cannot certify a sign, this
//! module converts every coordinate to an exact integer multiple of a common
//! power of two and evaluates the determinant with a small arbitrary precision
//! integer.
//!
//! An `f64` is a dyadic rational, so this conversion is exact for finite input.

use std::cmp::Ordering;

/// A sign-magnitude arbitrary precision integer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigInt {
    negative: bool,
    /// Little-endian 64-bit limbs, with no trailing zero limbs.
    mag: Vec<u64>,
}

impl BigInt {
    pub fn zero() -> Self {
        Self {
            negative: false,
            mag: Vec::new(),
        }
    }

    pub fn from_u64(v: u64) -> Self {
        let mut b = Self {
            negative: false,
            mag: vec![v],
        };
        b.normalize();
        b
    }

    /// Build `mantissa * 2^shift` exactly.
    pub fn from_mantissa_shift(mantissa: i64, shift: u32) -> Self {
        if mantissa == 0 {
            return Self::zero();
        }
        let negative = mantissa < 0;
        let mut mag = vec![(mantissa.unsigned_abs())];
        shl_mag(&mut mag, shift);
        let mut b = Self { negative, mag };
        b.normalize();
        b
    }

    fn normalize(&mut self) {
        while self.mag.last() == Some(&0) {
            self.mag.pop();
        }
        if self.mag.is_empty() {
            self.negative = false;
        }
    }

    pub fn is_zero(&self) -> bool {
        self.mag.is_empty()
    }

    pub fn sign(&self) -> i8 {
        if self.is_zero() {
            0
        } else if self.negative {
            -1
        } else {
            1
        }
    }

    fn cmp_abs(&self, other: &Self) -> Ordering {
        match self.mag.len().cmp(&other.mag.len()) {
            Ordering::Equal => {
                for (a, b) in self.mag.iter().rev().zip(other.mag.iter().rev()) {
                    match a.cmp(b) {
                        Ordering::Equal => continue,
                        ord => return ord,
                    }
                }
                Ordering::Equal
            }
            ord => ord,
        }
    }

    pub fn add(&self, other: &Self) -> Self {
        if self.negative == other.negative {
            let mut out = Self {
                negative: self.negative,
                mag: add_mag(&self.mag, &other.mag),
            };
            out.normalize();
            return out;
        }
        match self.cmp_abs(other) {
            Ordering::Equal => Self::zero(),
            Ordering::Greater => {
                let mut out = Self {
                    negative: self.negative,
                    mag: sub_mag(&self.mag, &other.mag),
                };
                out.normalize();
                out
            }
            Ordering::Less => {
                let mut out = Self {
                    negative: other.negative,
                    mag: sub_mag(&other.mag, &self.mag),
                };
                out.normalize();
                out
            }
        }
    }

    pub fn neg(&self) -> Self {
        let mut out = self.clone();
        if !out.is_zero() {
            out.negative = !out.negative;
        }
        out
    }

    pub fn sub(&self, other: &Self) -> Self {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        let mut out = vec![0u64; self.mag.len() + other.mag.len()];
        for (i, &a) in self.mag.iter().enumerate() {
            let mut carry: u128 = 0;
            for (j, &b) in other.mag.iter().enumerate() {
                let cur = out[i + j] as u128 + (a as u128) * (b as u128) + carry;
                out[i + j] = cur as u64;
                carry = cur >> 64;
            }
            let mut k = i + other.mag.len();
            while carry != 0 {
                let cur = out[k] as u128 + carry;
                out[k] = cur as u64;
                carry = cur >> 64;
                k += 1;
                if k == out.len() && carry != 0 {
                    out.push(0);
                }
            }
        }
        let mut b = Self {
            negative: self.negative != other.negative,
            mag: out,
        };
        b.normalize();
        b
    }
}

fn add_mag(a: &[u64], b: &[u64]) -> Vec<u64> {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n + 1);
    let mut carry = 0u128;
    for i in 0..n {
        let av = a.get(i).copied().unwrap_or(0) as u128;
        let bv = b.get(i).copied().unwrap_or(0) as u128;
        let cur = av + bv + carry;
        out.push(cur as u64);
        carry = cur >> 64;
    }
    if carry != 0 {
        out.push(carry as u64);
    }
    out
}

/// Subtract magnitudes, requiring `a >= b`.
fn sub_mag(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0i128;
    for i in 0..a.len() {
        let av = a[i] as i128;
        let bv = b.get(i).copied().unwrap_or(0) as i128;
        let mut cur = av - bv - borrow;
        if cur < 0 {
            cur += 1i128 << 64;
            borrow = 1;
        } else {
            borrow = 0;
        }
        out.push(cur as u64);
    }
    while out.len() > 1 && out.last() == Some(&0) {
        out.pop();
    }
    out
}

fn shl_mag(mag: &mut Vec<u64>, shift: u32) {
    if mag.is_empty() || shift == 0 {
        return;
    }
    let words = (shift / 64) as usize;
    let bits = shift % 64;
    if words > 0 {
        let mut prefix = vec![0u64; words];
        prefix.append(mag);
        *mag = prefix;
    }
    if bits > 0 {
        let mut carry = 0u64;
        for limb in mag.iter_mut() {
            let v = *limb;
            *limb = (v << bits) | carry;
            carry = v >> (64 - bits);
        }
        if carry != 0 {
            mag.push(carry);
        }
    }
}

/// Decompose a finite `f64` into `mantissa * 2^exp` with an integer mantissa.
///
/// The mantissa is at most 53 bits in magnitude.
pub fn decompose(x: f64) -> Option<(i64, i32)> {
    if !x.is_finite() {
        return None;
    }
    if x == 0.0 {
        return Some((0, 0));
    }
    let bits = x.to_bits();
    let negative = (bits >> 63) != 0;
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & ((1u64 << 52) - 1);
    let (mag, exp) = if raw_exp == 0 {
        (frac, -1074)
    } else {
        ((1u64 << 52) | frac, raw_exp - 1075)
    };
    let signed = if negative {
        -(mag as i64)
    } else {
        mag as i64
    };
    Some((signed, exp))
}

/// The common exponent used to scale a predicate input exactly.
fn common_exponent(values: &[f64]) -> Option<i32> {
    let mut min_exp = i32::MAX;
    for &v in values {
        let (_, e) = decompose(v)?;
        min_exp = min_exp.min(e);
    }
    if min_exp == i32::MAX {
        min_exp = 0;
    }
    // Guard against pathological exponent spreads. Real CAD coordinates are
    // nowhere near this spread; refusing is better than allocating unboundedly.
    for &v in values {
        let (_, e) = decompose(v)?;
        if (e - min_exp) as i64 > 4096 {
            return None;
        }
    }
    Some(min_exp)
}

fn scaled_integer(x: f64, common: i32) -> Option<BigInt> {
    let (mantissa, exp) = decompose(x)?;
    let shift = (exp - common) as u32;
    Some(BigInt::from_mantissa_shift(mantissa, shift))
}

/// Exact sign of the 2D orientation determinant.
///
/// Returns `Some(1)` when `a`, `b`, `c` turn counter-clockwise, `Some(-1)` for
/// clockwise, and `Some(0)` for collinear points.
pub fn orient2d_exact(a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> Option<i8> {
    let common = common_exponent(&[a.0, a.1, b.0, b.1, c.0, c.1])?;
    let ax = scaled_integer(a.0, common)?;
    let ay = scaled_integer(a.1, common)?;
    let bx = scaled_integer(b.0, common)?;
    let by = scaled_integer(b.1, common)?;
    let cx = scaled_integer(c.0, common)?;
    let cy = scaled_integer(c.1, common)?;
    let dx1 = bx.sub(&ax);
    let dy1 = by.sub(&ay);
    let dx2 = cx.sub(&ax);
    let dy2 = cy.sub(&ay);
    let det = dx1.mul(&dy2).sub(&dy1.mul(&dx2));
    Some(det.sign())
}

/// Exact sign of the 3D orientation determinant.
///
/// Positive means `d` lies on the side of the plane `abc` toward
/// `cross(b - a, c - a)`, matching a right-handed coordinate system.
pub fn orient3d_exact(a: (f64, f64, f64), b: (f64, f64, f64), c: (f64, f64, f64), d: (f64, f64, f64)) -> Option<i8> {
    let common = common_exponent(&[
        a.0, a.1, a.2, b.0, b.1, b.2, c.0, c.1, c.2, d.0, d.1, d.2,
    ])?;
    let ax = scaled_integer(a.0, common)?;
    let ay = scaled_integer(a.1, common)?;
    let az = scaled_integer(a.2, common)?;
    let bx = scaled_integer(b.0, common)?;
    let by = scaled_integer(b.1, common)?;
    let bz = scaled_integer(b.2, common)?;
    let cx = scaled_integer(c.0, common)?;
    let cy = scaled_integer(c.1, common)?;
    let cz = scaled_integer(c.2, common)?;
    let dx = scaled_integer(d.0, common)?;
    let dy = scaled_integer(d.1, common)?;
    let dz = scaled_integer(d.2, common)?;

    // Vectors from d to a, b, c.
    let px = ax.sub(&dx);
    let py = ay.sub(&dy);
    let pz = az.sub(&dz);
    let qx = bx.sub(&dx);
    let qy = by.sub(&dy);
    let qz = bz.sub(&dz);
    let rx = cx.sub(&dx);
    let ry = cy.sub(&dy);
    let rz = cz.sub(&dz);

    // det[[px,py,pz],[qx,qy,qz],[rx,ry,rz]]
    let m0 = qy.mul(&rz).sub(&qz.mul(&ry));
    let m1 = qx.mul(&rz).sub(&qz.mul(&rx));
    let m2 = qx.mul(&ry).sub(&qy.mul(&rx));
    let det = px.mul(&m0).sub(&py.mul(&m1)).add(&pz.mul(&m2));
    // The matrix determinant is the negative of the dot-product orientation.
    Some(-det.sign())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bigint_arithmetic() {
        let a = BigInt::from_u64(u64::MAX);
        let b = BigInt::from_u64(1);
        let c = a.add(&b);
        assert_eq!(c.mag, vec![0, 1]);
        assert_eq!(c.sub(&b), a);
        let d = BigInt::from_mantissa_shift(-3, 70);
        assert_eq!(d.sign(), -1);
        assert_eq!(d.add(&d.neg()).sign(), 0);
    }

    #[test]
    fn decompose_known_values() {
        assert_eq!(decompose(1.0), Some((1 << 52, -52)));
        assert_eq!(decompose(0.5), Some((1 << 52, -53)));
        assert_eq!(decompose(-2.0), Some((-(1 << 52), -51)));
        assert_eq!(decompose(0.0), Some((0, 0)));
        assert_eq!(decompose(f64::INFINITY), None);
    }

    #[test]
    fn exact_orient2d_matches_known_cases() {
        assert_eq!(orient2d_exact((0.0, 0.0), (1.0, 0.0), (0.0, 1.0)), Some(1));
        assert_eq!(orient2d_exact((0.0, 0.0), (0.0, 1.0), (1.0, 0.0)), Some(-1));
        assert_eq!(orient2d_exact((0.0, 0.0), (1.0, 1.0), (2.0, 2.0)), Some(0));
    }

    #[test]
    fn exact_orientation_survives_cancellation() {
        // The naive determinant loses the tiny offset; the exact path does not.
        let a = (0.0, 0.0);
        let b = (1.0, 1.0);
        let c = (0.5 + 1.0e-16, 0.5);
        assert_eq!(orient2d_exact(a, b, c), Some(-1));
        let naive = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        assert!(naive <= 0.0);
    }

    #[test]
    fn exact_orient3d_sign_convention() {
        let a = (0.0, 0.0, 0.0);
        let b = (1.0, 0.0, 0.0);
        let c = (0.0, 1.0, 0.0);
        assert_eq!(orient3d_exact(a, b, c, (0.0, 0.0, 1.0)), Some(1));
        assert_eq!(orient3d_exact(a, b, c, (0.0, 0.0, -1.0)), Some(-1));
        assert_eq!(orient3d_exact(a, b, c, (1.0, 1.0, 0.0)), Some(0));
    }
}
