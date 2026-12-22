//! Pages libres, à prêter puis à reprendre.

/// Morceaux de mémoire libre que la liste peut retenir. Le micrologiciel en laisse une
/// dizaine.
const CAPACITY: usize = 128;

/// Pages libres, dans l'ordre. Deux plages voisines n'en font qu'une.
pub struct FreePages {
    ranges: [Range; CAPACITY],
    count: usize,
}

#[derive(Clone, Copy)]
struct Range {
    first: u64,
    pages: u64,
}

impl Range {
    const EMPTY: Range = Range { first: 0, pages: 0 };

    fn end(&self) -> u64 {
        self.first + self.pages
    }
}

/// Raison de ne pas ajouter des pages à la liste. Elle reste alors comme elle était.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Une de ces pages est déjà libre : elle serait prêtée deux fois.
    AlreadyFree,
    /// La mémoire libre est en trop de morceaux.
    TooScattered,
}

impl FreePages {
    pub const fn new() -> Self {
        FreePages {
            ranges: [Range::EMPTY; CAPACITY],
            count: 0,
        }
    }

    pub fn total(&self) -> u64 {
        self.known().iter().map(|range| range.pages).sum()
    }

    /// Plus grand nombre de pages qui se suivent.
    pub fn largest(&self) -> u64 {
        let sizes = self.known().iter().map(|range| range.pages);
        sizes.max().unwrap_or(0)
    }

    /// Retire `pages` pages qui se suivent et rend le numéro de la première. Elles
    /// viennent de la plus petite plage qui suffit, pour garder les grandes entières.
    pub fn take(&mut self, pages: u64) -> Option<u64> {
        let ranges = &mut self.ranges[..self.count];
        let large_enough = ranges
            .iter()
            .enumerate()
            .filter(|(_, range)| range.pages >= pages.max(1));
        let (place, _) = large_enough.min_by_key(|(_, range)| range.pages)?;
        let range = &mut ranges[place];
        let first = range.first;
        range.first += pages;
        range.pages -= pages;
        if range.pages == 0 {
            self.remove(place);
        }
        Some(first)
    }

    /// Ajoute des pages : celles que donne le micrologiciel, puis celles qu'on rend.
    pub fn add(&mut self, first: u64, pages: u64) -> Result<(), Refused> {
        if pages == 0 {
            return Ok(());
        }
        let new = Range { first, pages };
        let place = self.known().partition_point(|range| range.first < first);
        let before = place.checked_sub(1).map(|place| self.ranges[place]);
        let after = self.known().get(place).copied();
        if before.is_some_and(|range| range.end() > first)
            || after.is_some_and(|range| range.first < new.end())
        {
            return Err(Refused::AlreadyFree);
        }
        let joins_before = before.is_some_and(|range| range.end() == first);
        let joins_after = after.is_some_and(|range| range.first == new.end());
        match (joins_before, joins_after) {
            (true, true) => {
                self.ranges[place - 1].pages += pages + self.ranges[place].pages;
                self.remove(place);
            }
            (true, false) => self.ranges[place - 1].pages += pages,
            (false, true) => {
                self.ranges[place].first = first;
                self.ranges[place].pages += pages;
            }
            (false, false) if self.count == CAPACITY => return Err(Refused::TooScattered),
            (false, false) => {
                self.ranges.copy_within(place..self.count, place + 1);
                self.ranges[place] = new;
                self.count += 1;
            }
        }
        Ok(())
    }

    fn known(&self) -> &[Range] {
        &self.ranges[..self.count]
    }

    fn remove(&mut self, place: usize) {
        self.ranges.copy_within(place + 1..self.count, place);
        self.count -= 1;
    }
}

impl Default for FreePages {
    fn default() -> Self {
        FreePages::new()
    }
}
