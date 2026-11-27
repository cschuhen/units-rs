/// SI base exponents `[L, M, T, I, Θ, N, J]` plus plane angle `angle`.
///
/// Stored once per named unit in static Flash `.rodata` (`UNIT_TABLE`) and
/// computed on demand by [`crate::Unit::dimension`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Dimension {
    pub length: i8,
    pub mass: i8,
    pub time: i8,
    pub current: i8,
    pub temperature: i8,
    pub amount: i8,
    pub luminous: i8,
    pub angle: i8,
}

impl Dimension {
    pub const ZERO: Self = Self {
        length: 0,
        mass: 0,
        time: 0,
        current: 0,
        temperature: 0,
        amount: 0,
        luminous: 0,
        angle: 0,
    };

    pub const LENGTH: Self = Self { length: 1, ..Self::ZERO };
    pub const MASS: Self = Self { mass: 1, ..Self::ZERO };
    pub const TIME: Self = Self { time: 1, ..Self::ZERO };
    pub const CURRENT: Self = Self { current: 1, ..Self::ZERO };
    pub const TEMPERATURE: Self = Self { temperature: 1, ..Self::ZERO };
    pub const AMOUNT: Self = Self { amount: 1, ..Self::ZERO };
    pub const LUMINOUS: Self = Self { luminous: 1, ..Self::ZERO };
    pub const ANGLE: Self = Self { angle: 1, ..Self::ZERO };

    pub const SPEED: Self = Self::LENGTH.div(Self::TIME);
    pub const ACCELERATION: Self = Self::SPEED.div(Self::TIME);
    pub const VOLUME: Self = Self::LENGTH.pow(3);
    pub const VOLUME_RATE: Self = Self::VOLUME.div(Self::TIME);
    pub const FUEL_ECONOMY: Self = Self::VOLUME.div(Self::LENGTH);
    pub const PRESSURE: Self = Self {
        length: -1,
        mass: 1,
        time: -2,
        ..Self::ZERO
    };
    pub const ENERGY: Self = Self {
        length: 2,
        mass: 1,
        time: -2,
        ..Self::ZERO
    };
    pub const POWER: Self = Self::ENERGY.div(Self::TIME);
    pub const CHARGE: Self = Self::CURRENT.mul(Self::TIME);
    pub const VOLTAGE: Self = Self::POWER.div(Self::CURRENT);
    pub const FREQUENCY: Self = Self::ZERO.div(Self::TIME);

    /// Combine two dimensions by multiplication (adds exponents).
    #[inline]
    pub const fn mul(self, rhs: Self) -> Self {
        Self {
            length: self.length + rhs.length,
            mass: self.mass + rhs.mass,
            time: self.time + rhs.time,
            current: self.current + rhs.current,
            temperature: self.temperature + rhs.temperature,
            amount: self.amount + rhs.amount,
            luminous: self.luminous + rhs.luminous,
            angle: self.angle + rhs.angle,
        }
    }

    /// Combine two dimensions by division (subtracts exponents).
    #[inline]
    pub const fn div(self, rhs: Self) -> Self {
        Self {
            length: self.length - rhs.length,
            mass: self.mass - rhs.mass,
            time: self.time - rhs.time,
            current: self.current - rhs.current,
            temperature: self.temperature - rhs.temperature,
            amount: self.amount - rhs.amount,
            luminous: self.luminous - rhs.luminous,
            angle: self.angle - rhs.angle,
        }
    }

    /// Raise a dimension to an integer power (multiplies exponents).
    #[inline]
    pub const fn pow(self, exp: i8) -> Self {
        Self {
            length: self.length * exp,
            mass: self.mass * exp,
            time: self.time * exp,
            current: self.current * exp,
            temperature: self.temperature * exp,
            amount: self.amount * exp,
            luminous: self.luminous * exp,
            angle: self.angle * exp,
        }
    }

    /// Invert a dimension (negates exponents).
    #[inline]
    pub const fn inv(self) -> Self {
        self.pow(-1)
    }
}
