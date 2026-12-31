//! Reproducible test choices only. Never used for vault tokens.
pub struct Choices(u64);

impl Choices {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn below(&mut self, bound: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 32) as usize) % bound
    }

    pub fn pick<'a>(&mut self, choices: &'a [&str]) -> &'a str {
        choices[self.below(choices.len())]
    }
}
