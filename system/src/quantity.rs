//! Mesures écrites pour un lecteur humain.

use core::fmt;

/// Quantité de mémoire, en Kio. S'écrit en Mio, avec un chiffre après la virgule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size(pub u64);

impl fmt::Display for Size {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tenths = self.0 * 10 / 1024;
        write!(formatter, "{},{} Mio", tenths / 10, tenths % 10)
    }
}

/// Durée, en secondes. Les unités trop grandes pour elle ne s'écrivent pas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Duration(pub u64);

impl fmt::Display for Duration {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let seconds = self.0;
        let (days, hours) = (seconds / 86_400, seconds / 3_600 % 24);
        let (minutes, rest) = (seconds / 60 % 60, seconds % 60);
        if days > 0 {
            write!(formatter, "{days} j ")?;
        }
        if days > 0 || hours > 0 {
            write!(formatter, "{hours} h ")?;
        }
        if seconds >= 60 {
            write!(formatter, "{minutes} min ")?;
        }
        write!(formatter, "{rest} s")
    }
}

/// Grand nombre, dont les chiffres sont groupés par trois.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Count(pub u64);

impl fmt::Display for Count {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut unit = 1;
        while self.0 / unit >= 1_000 {
            unit *= 1_000;
        }
        write!(formatter, "{}", self.0 / unit)?;
        while unit > 1 {
            unit /= 1_000;
            write!(formatter, " {:03}", self.0 / unit % 1_000)?;
        }
        Ok(())
    }
}
