//! The last step: a thing of the mod's own is said with its kind where its name alone is another thing of the game's.

use std::path::Path;

use super::front::{Front, Laid, Reading, Wrong};
use super::token::Error;

pub(super) fn learn(_: &mut Front, _: &Reading, _: &Laid) -> Result<(), Error> {
    Ok(())
}

pub(super) fn lay(front: &Front, file: &Path, laid: &mut Laid) -> Result<(), Wrong> {
    super::names::lay_things(front, file, laid);
    Ok(())
}
