//! What the constants of the mod are that are whole numbers. A list of texts needs a troop for each of its texts, and
//! how long `array[1..most] of text` is only the constant says.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::front::{Front, Knows, Laid, Reading, Said, Wrong};
use super::token::{snake, Error};

#[derive(Debug, Default, Clone)]
pub struct Counts(BTreeMap<String, (PathBuf, String)>);

impl Counts {
    /// `5`, or a constant that is one.
    pub(super) fn number(&self, said: &str) -> Option<i64> {
        self.sum(said, 0)
    }

    /// `a * 2 + b`, `deep` constants inside one another.
    fn sum(&self, said: &str, deep: usize) -> Option<i64> {
        let said = said.trim();
        if deep > 20 {
            return None;
        }
        if let Some(at) = said.rfind(['+', '-']).filter(|at| *at > 0) {
            let (a, b) = (self.sum(&said[..at], deep + 1)?, self.sum(&said[at + 1..], deep + 1)?);
            return if said[at..].starts_with('+') { a.checked_add(b) } else { a.checked_sub(b) };
        }
        if let Some((a, b)) = said.rsplit_once('*') {
            return self.sum(a, deep + 1)?.checked_mul(self.sum(b, deep + 1)?);
        }
        said.parse().ok().or_else(|| self.sum(&self.0.get(&snake(said))?.1, deep + 1))
    }
}

pub(super) fn learn(front: &mut Front, reading: &Reading, laid: &Laid) -> Result<(), Error> {
    front.counts.0.retain(|_, (file, _)| file != reading.file);
    let whole = super::fields::const_block(&laid.text);
    for line in whole.as_deref().unwrap_or(&laid.text).lines() {
        let Some(told) = line.get(..6).filter(|word| word.eq_ignore_ascii_case("const ")).map(|_| &line[6..]) else { continue };
        for one in told.split("//").next().unwrap_or_default().split(';') {
            if let Some((name, value)) = one.split_once('=')
                && !value.contains(['\'', '"', '[', '(', ':'])
            {
                front.counts.0.insert(snake(name.split(':').next().unwrap_or_default().trim()), (reading.file.to_path_buf(), value.trim().to_owned()));
            }
        }
    }
    Ok(())
}

impl Knows for Counts {
    fn told_by(&self, file: &Path) -> Vec<Said> {
        self.0.iter().filter(|(_, (of, _))| of == file).map(|(name, (_, value))| Said { name: name.clone(), all: value.clone(), elsewhere: true }).collect()
    }
}

pub(super) fn lay(_: &Front, _: &Path, _: &mut Laid) -> Result<(), Wrong> {
    Ok(())
}
