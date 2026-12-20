use crate::floating;
use core::{
    fmt,
    hash::{Hash, Hasher},
};

#[cfg_attr(feature = "jsonschema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy)]
pub enum Number {
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    I8(i8),
    I16(i16),
    I32(i32),
    I64(i64),
    F32(f32),
    F64(f64),
}

/// 2^64, as an f64. Every integer variant lies strictly within (-2^64, 2^64).
const TWO_POW_64: f64 = 18_446_744_073_709_551_616.0;

/// A number normalized for cross-variant comparison.
#[derive(Clone, Copy)]
enum Repr {
    Int(i128),
    Float(f64),
}

/// Compare an integer with a float by numeric value, without losing precision.
/// NaN is treated as greater than everything, matching `floating::cmp`.
fn cmp_int_float(i: i128, f: f64) -> core::cmp::Ordering {
    use core::cmp::Ordering;
    if f.is_nan() || f >= TWO_POW_64 {
        return Ordering::Less;
    }
    if f <= -TWO_POW_64 {
        return Ordering::Greater;
    }
    // `f` is within the i128 range here, so the cast truncates toward zero.
    let t = f as i128;
    match i.cmp(&t) {
        Ordering::Equal => {
            let frac = f - (t as f64);
            if frac > 0.0 {
                Ordering::Less
            } else if frac < 0.0 {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        }
        o => o,
    }
}

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == core::cmp::Ordering::Equal
    }
}

impl Eq for Number {}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Number {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        match (self.repr(), other.repr()) {
            (Repr::Int(l), Repr::Int(r)) => l.cmp(&r),
            (Repr::Float(l), Repr::Float(r)) => floating::cmp(l, r),
            (Repr::Int(l), Repr::Float(r)) => cmp_int_float(l, r),
            (Repr::Float(l), Repr::Int(r)) => cmp_int_float(r, l).reverse(),
        }
    }
}

impl Hash for Number {
    // Must agree with `Eq`: numbers that compare equal across variants
    // (e.g. `I8(1)`, `U64(1)` and `F64(1.0)`) must hash identically.
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self.repr() {
            Repr::Int(i) => i.hash(state),
            Repr::Float(f) => {
                if f > -TWO_POW_64 && f < TWO_POW_64 && f == (f as i128) as f64 {
                    // Integral float; hash like the equal integer.
                    (f as i128).hash(state)
                } else {
                    floating::hash(&f, state)
                }
            }
        }
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Number::U8(i) => write!(f, "{}", i),
            Number::I8(i) => write!(f, "{}", i),
            Number::U16(i) => write!(f, "{}", i),
            Number::I16(i) => write!(f, "{}", i),
            Number::I32(i) => write!(f, "{}", i),
            Number::U32(i) => write!(f, "{}", i),
            Number::I64(i) => write!(f, "{}", i),
            Number::U64(i) => write!(f, "{}", i),
            #[cfg(not(feature = "ryu"))]
            Number::F32(n) => write!(f, "{}", n),
            #[cfg(feature = "ryu")]
            Number::F32(n) => write!(f, "{}", ryu::Buffer::new().format(n)),
            #[cfg(not(feature = "ryu"))]
            Number::F64(n) => write!(f, "{}", n),
            #[cfg(feature = "ryu")]
            Number::F64(n) => write!(f, "{}", ryu::Buffer::new().format(n)),
        }
    }
}

macro_rules! as_method {
    ($method: ident, $is_method: ident, $variant: ident, $ty: ty) => {
        /// Converts with `as` semantics: integers wrap, floats saturate (NaN becomes 0).
        #[inline]
        pub fn $method(&self) -> $ty {
            match *self {
                Number::U8(i) => i as $ty,
                Number::I8(i) => i as $ty,
                Number::U16(i) => i as $ty,
                Number::I16(i) => i as $ty,
                Number::U32(i) => i as $ty,
                Number::I32(i) => i as $ty,
                Number::U64(i) => i as $ty,
                Number::I64(i) => i as $ty,
                Number::F32(n) => n as $ty,
                Number::F64(n) => n as $ty,
            }
        }

        #[inline]
        pub fn $is_method(&self) -> bool {
            match self {
                Self::$variant(_) => true,
                _ => false,
            }
        }
    };
}

impl Number {
    #[inline]
    fn repr(&self) -> Repr {
        match *self {
            Number::U8(i) => Repr::Int(i as i128),
            Number::I8(i) => Repr::Int(i as i128),
            Number::U16(i) => Repr::Int(i as i128),
            Number::I16(i) => Repr::Int(i as i128),
            Number::U32(i) => Repr::Int(i as i128),
            Number::I32(i) => Repr::Int(i as i128),
            Number::U64(i) => Repr::Int(i as i128),
            Number::I64(i) => Repr::Int(i as i128),
            Number::F32(n) => Repr::Float(n as f64),
            Number::F64(n) => Repr::Float(n),
        }
    }

    as_method!(as_u64, is_u64, U64, u64);
    as_method!(as_i64, is_i64, I64, i64);
    as_method!(as_i8, is_i8, I8, i8);
    as_method!(as_u8, is_u8, U8, u8);
    as_method!(as_i16, is_i16, I16, i16);
    as_method!(as_u16, is_u16, U16, u16);
    as_method!(as_i32, is_i32, I32, i32);
    as_method!(as_u32, is_u32, U32, u32);

    #[inline]
    pub fn as_f32(&self) -> f32 {
        match *self {
            Number::U8(i) => i as f32,
            Number::I8(i) => i as f32,
            Number::U16(i) => i as f32,
            Number::I16(i) => i as f32,
            Number::I32(i) => i as f32,
            Number::U32(i) => i as f32,
            Number::I64(i) => i as f32,
            Number::U64(i) => i as f32,
            Number::F32(n) => n,
            Number::F64(n) => n as f32,
        }
    }

    #[inline]
    pub fn as_f64(&self) -> f64 {
        match *self {
            Number::U8(i) => i as f64,
            Number::I8(i) => i as f64,
            Number::U16(i) => i as f64,
            Number::I16(i) => i as f64,
            Number::I32(i) => i as f64,
            Number::U32(i) => i as f64,
            Number::I64(i) => i as f64,
            Number::U64(i) => i as f64,
            Number::F32(n) => n as f64,
            Number::F64(n) => n,
        }
    }

    #[inline]
    pub fn is_float(&self) -> bool {
        matches!(self, Number::F32(_) | Number::F64(_))
    }

    #[inline]
    pub fn is_integer(&self) -> bool {
        !self.is_float()
    }
}

/// Arithmetic between two numbers.
///
/// - If either operand is a float, the result is a float: `F64` if either
///   operand is `F64`, otherwise `F32`.
/// - Otherwise the result keeps the type of the left operand. The operation is
///   evaluated exactly (in `i128`) and then wrapped into that type, so mixed
///   signedness (e.g. `U8(1) - I8(-1)`) gives the mathematically correct
///   result, and overflow wraps instead of panicking.
/// - Integer division by zero panics, like Rust's built-in integer division.
macro_rules! arit_impl {
    ($lhs: expr, $rhs: expr, $int_op: expr, $op: tt) => {{
        let (lhs, rhs): (Number, Number) = ($lhs, $rhs);
        match (lhs.repr(), rhs.repr()) {
            (Repr::Int(l), Repr::Int(r)) => {
                let v: i128 = $int_op(l, r);
                match lhs {
                    Number::U8(_) => Number::U8(v as u8),
                    Number::I8(_) => Number::I8(v as i8),
                    Number::U16(_) => Number::U16(v as u16),
                    Number::I16(_) => Number::I16(v as i16),
                    Number::U32(_) => Number::U32(v as u32),
                    Number::I32(_) => Number::I32(v as i32),
                    Number::U64(_) => Number::U64(v as u64),
                    Number::I64(_) => Number::I64(v as i64),
                    Number::F32(_) | Number::F64(_) => unreachable!(),
                }
            }
            _ => {
                if matches!(lhs, Number::F64(_)) || matches!(rhs, Number::F64(_)) {
                    Number::F64(lhs.as_f64() $op rhs.as_f64())
                } else {
                    Number::F32(lhs.as_f32() $op rhs.as_f32())
                }
            }
        }
    }};
}

impl<V: Into<Number>> core::ops::Add<V> for Number {
    type Output = Number;
    fn add(self, rhs: V) -> Self::Output {
        arit_impl!(self, rhs.into(), i128::wrapping_add, +)
    }
}

impl<V: Into<Number>> core::ops::AddAssign<V> for Number {
    fn add_assign(&mut self, rhs: V) {
        *self = *self + rhs;
    }
}

impl<V: Into<Number>> core::ops::Sub<V> for Number {
    type Output = Number;
    fn sub(self, rhs: V) -> Self::Output {
        arit_impl!(self, rhs.into(), i128::wrapping_sub, -)
    }
}

impl<V: Into<Number>> core::ops::SubAssign<V> for Number {
    fn sub_assign(&mut self, rhs: V) {
        *self = *self - rhs;
    }
}

impl<V: Into<Number>> core::ops::Mul<V> for Number {
    type Output = Number;
    fn mul(self, rhs: V) -> Self::Output {
        arit_impl!(self, rhs.into(), i128::wrapping_mul, *)
    }
}

impl<V: Into<Number>> core::ops::MulAssign<V> for Number {
    fn mul_assign(&mut self, rhs: V) {
        *self = *self * rhs;
    }
}

impl<V: Into<Number>> core::ops::Div<V> for Number {
    type Output = Number;
    fn div(self, rhs: V) -> Self::Output {
        arit_impl!(self, rhs.into(), |l: i128, r: i128| l / r, /)
    }
}

impl<V: Into<Number>> core::ops::DivAssign<V> for Number {
    fn div_assign(&mut self, rhs: V) {
        *self = *self / rhs;
    }
}

#[cfg(test)]
mod tests {
    use super::Number::{self, *};
    use core::cmp::Ordering;
    use core::hash::{Hash, Hasher};

    fn hash_of(n: Number) -> u64 {
        struct Fnv(u64);
        impl Hasher for Fnv {
            fn finish(&self) -> u64 {
                self.0
            }
            fn write(&mut self, bytes: &[u8]) {
                for b in bytes {
                    self.0 = (self.0 ^ *b as u64).wrapping_mul(0x100000001b3);
                }
            }
        }
        let mut h = Fnv(0xcbf29ce484222325);
        n.hash(&mut h);
        h.finish()
    }

    #[test]
    fn eq_across_variants() {
        assert_eq!(I8(-1), I64(-1));
        assert_eq!(U8(1), I64(1));
        assert_eq!(U8(1), F64(1.0));
        assert_eq!(F32(0.5), F64(0.5));
        assert_eq!(F64(0.0), F64(-0.0));
        assert_eq!(F64(f64::NAN), F32(f32::NAN));
        assert_ne!(I8(-1), U64(u64::MAX));
        assert_ne!(U8(1), F64(1.5));
        assert_ne!(I8(-1), U8(255));
        assert_ne!(I64(-1), F64(0.0));
        assert_ne!(U64(u64::MAX), F64(u64::MAX as f64));
    }

    #[test]
    fn ordering_across_variants() {
        assert_eq!(I8(-1).cmp(&U8(1)), Ordering::Less);
        assert_eq!(U8(1).cmp(&I8(-1)), Ordering::Greater);
        assert_eq!(U8(1).cmp(&F64(1.5)), Ordering::Less);
        assert_eq!(F64(1.5).cmp(&U8(1)), Ordering::Greater);
        assert_eq!(I8(-1).cmp(&F64(-1.5)), Ordering::Greater);
        assert_eq!(U64(u64::MAX).cmp(&F64(f64::INFINITY)), Ordering::Less);
        assert_eq!(I64(i64::MIN).cmp(&F64(f64::NEG_INFINITY)), Ordering::Greater);
        assert_eq!(U8(1).cmp(&F64(f64::NAN)), Ordering::Less);
        assert_eq!(F64(f64::NAN).cmp(&U8(1)), Ordering::Greater);
    }

    #[test]
    fn hash_matches_eq() {
        let all = [
            U8(1),
            I8(1),
            U64(1),
            F32(1.0),
            F64(1.0),
            U8(0),
            F64(0.0),
            F64(-0.0),
            I8(-1),
            F64(-1.0),
        ];
        for a in all {
            for b in all {
                if a == b {
                    assert_eq!(hash_of(a), hash_of(b), "{a:?} vs {b:?}");
                }
            }
        }
        assert_eq!(hash_of(F64(f64::NAN)), hash_of(F32(f32::NAN)));
    }

    #[test]
    fn arithmetic() {
        assert_eq!(U8(1) - I8(-1), U8(2));
        assert_eq!(I8(5) + F64(-1.5), F64(3.5));
        assert_eq!(I32(3) * F32(0.5), F32(1.5));
        assert_eq!(F32(1.0) + I64(2), F32(3.0));
        assert_eq!(F32(1.0) + F64(2.0), F64(3.0));
        assert_eq!(I8(7) / I8(2), I8(3));
        assert_eq!(U8(200) + U8(100), U8(44));
        assert_eq!(U8(0) - U8(1), U8(255));
        assert_eq!(U64(u64::MAX) * U64(u64::MAX), U64(1));
        assert!(matches!(U8(1) + I8(-1), U8(0)));

        let mut n = U8(1);
        n += 2i32;
        assert!(matches!(n, U8(3)));
    }

    #[test]
    fn as_conversions() {
        assert_eq!(F64(-1.5).as_i64(), -1);
        assert_eq!(F64(-1.5).as_i8(), -1);
        assert_eq!(F64(300.0).as_u8(), 255);
        assert_eq!(I8(-1).as_i64(), -1);
    }
}
