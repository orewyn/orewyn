//! Reads the packed definition of `dialogs.wit`.

use crate::model::Text;
use crate::model::item::ItemTable;
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_items;

pub(super) fn failed(e: impl Into<String>) -> ContractError {
    ContractError::Failed(e.into())
}

/// The bytes that are left, and the items that a text may show.
pub(super) struct Reader<'a>(pub(super) &'a [u8], pub(super) &'a ItemTable);

impl<'a> Reader<'a> {
    pub(super) fn take(&mut self, n: usize) -> Result<&'a [u8], ContractError> {
        let (head, rest) = self
            .0
            .split_at_checked(n)
            .ok_or_else(|| failed("the dialog is cut short"))?;
        self.0 = rest;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], ContractError> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Ok(out)
    }

    pub(super) fn byte(&mut self) -> Result<u8, ContractError> {
        Ok(self.array::<1>()?[0])
    }

    /// A byte that says yes or no.
    pub(super) fn flag(&mut self) -> Result<bool, ContractError> {
        Ok(self.byte()? != 0)
    }

    pub(super) fn short(&mut self) -> Result<u16, ContractError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    pub(super) fn word(&mut self) -> Result<u32, ContractError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub(super) fn number(&mut self) -> Result<f32, ContractError> {
        let n = f32::from_le_bytes(self.array()?);
        n.is_finite()
            .then_some(n)
            .ok_or_else(|| failed("a number of a slider is not finite"))
    }

    /// Bytes with a four-byte length.
    pub(super) fn block(&mut self) -> Result<&'a [u8], ContractError> {
        let len = self.word()?;
        self.take(usize::try_from(len).unwrap_or(usize::MAX))
    }

    pub(super) fn string(&mut self) -> Result<String, ContractError> {
        String::from_utf8(self.block()?.to_vec()).map_err(|_| failed("a string is not UTF-8"))
    }

    pub(super) fn text(&mut self) -> Result<Text, ContractError> {
        let block = self.block()?;
        host_items::text(self.1, block)
    }

    /// A text that an empty block leaves out.
    pub(super) fn optional_text(&mut self) -> Result<Option<Text>, ContractError> {
        let block = self.block()?;
        (!block.is_empty())
            .then(|| host_items::text(self.1, block))
            .transpose()
    }

    /// A count of one byte, at most `max`, and that many items.
    pub(super) fn list<T>(
        &mut self,
        max: usize,
        what: &str,
        mut one: impl FnMut(&mut Self) -> Result<T, ContractError>,
    ) -> Result<Vec<T>, ContractError> {
        let count = usize::from(self.byte()?);
        if count > max {
            return Err(failed(format!("a dialog has at most {max} {what}")));
        }
        (0..count).map(|_| one(self)).collect()
    }
}
