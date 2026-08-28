use core::cmp::Ordering;
use core::ops::{Add, Sub};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum TimeError {
    #[error("musical-time denominator cannot be zero")]
    ZeroDenominator,
    #[error("musical-time arithmetic overflow")]
    Overflow,
    #[error("musical-time operation requires project context")]
    ContextRequired,
    #[error("musical-time interval must be positive")]
    NonPositiveInterval,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Eq)]
pub struct MusicalTime {
    numerator: i64,
    denominator: u32,
}

impl MusicalTime {
    pub const ZERO: Self = Self {
        numerator: 0,
        denominator: 1,
    };

    pub fn new(numerator: i64, denominator: u32) -> Result<Self, TimeError> {
        if denominator == 0 {
            return Err(TimeError::ZeroDenominator);
        }
        if numerator == 0 {
            return Ok(Self::ZERO);
        }
        let divisor = gcd(numerator.unsigned_abs(), u64::from(denominator));
        Ok(Self {
            numerator: numerator / i64::try_from(divisor).map_err(|_| TimeError::Overflow)?,
            denominator: denominator / u32::try_from(divisor).map_err(|_| TimeError::Overflow)?,
        })
    }

    pub const fn numerator(self) -> i64 {
        self.numerator
    }
    pub const fn denominator(self) -> u32 {
        self.denominator
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, TimeError> {
        let lhs_scaled = i128::from(self.numerator) * i128::from(rhs.denominator);
        let rhs_scaled = i128::from(rhs.numerator) * i128::from(self.denominator);
        let numerator = lhs_scaled
            .checked_add(rhs_scaled)
            .ok_or(TimeError::Overflow)?;
        let denominator = u64::from(self.denominator)
            .checked_mul(u64::from(rhs.denominator))
            .ok_or(TimeError::Overflow)?;
        Self::new(
            i64::try_from(numerator).map_err(|_| TimeError::Overflow)?,
            u32::try_from(denominator).map_err(|_| TimeError::Overflow)?,
        )
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, TimeError> {
        let negated = rhs.numerator.checked_neg().ok_or(TimeError::Overflow)?;
        self.checked_add(Self {
            numerator: negated,
            denominator: rhs.denominator,
        })
    }

    pub fn checked_mul_i64(self, factor: i64) -> Result<Self, TimeError> {
        Self::new(
            self.numerator
                .checked_mul(factor)
                .ok_or(TimeError::Overflow)?,
            self.denominator,
        )
    }
}

impl PartialEq for MusicalTime {
    fn eq(&self, other: &Self) -> bool {
        self.numerator == other.numerator && self.denominator == other.denominator
    }
}

impl PartialOrd for MusicalTime {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for MusicalTime {
    fn cmp(&self, other: &Self) -> Ordering {
        (i128::from(self.numerator) * i128::from(other.denominator))
            .cmp(&(i128::from(other.numerator) * i128::from(self.denominator)))
    }
}

impl Add for MusicalTime {
    type Output = Result<Self, TimeError>;
    fn add(self, rhs: Self) -> Self::Output {
        self.checked_add(rhs)
    }
}

impl Sub for MusicalTime {
    type Output = Result<Self, TimeError>;
    fn sub(self, rhs: Self) -> Self::Output {
        self.checked_sub(rhs)
    }
}

const fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_orders_tuplets_exactly() {
        assert_eq!(
            MusicalTime::new(2, 6).unwrap(),
            MusicalTime::new(1, 3).unwrap()
        );
        assert!(MusicalTime::new(7, 12).unwrap() < MusicalTime::new(3, 4).unwrap());
    }

    #[test]
    fn checked_arithmetic_is_exact() {
        let sum = (MusicalTime::new(1, 3).unwrap() + MusicalTime::new(1, 6).unwrap()).unwrap();
        assert_eq!(sum, MusicalTime::new(1, 2).unwrap());
    }

    #[test]
    fn rejects_zero_denominator() {
        assert_eq!(MusicalTime::new(1, 0), Err(TimeError::ZeroDenominator));
    }
}
