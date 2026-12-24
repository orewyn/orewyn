//! The inputs of a dialog.

use std::collections::BTreeSet;

use crate::model::{
    DIALOG_HEIGHT, DIALOG_KEY, DIALOG_LINES, DIALOG_OPTIONS, DIALOG_TEXT, DialogInput, InputKind,
    Multiline,
};
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_dialogs::reader::{Reader, failed};

impl Reader<'_> {
    pub(super) fn input(&mut self) -> Result<DialogInput, ContractError> {
        let kind = self.byte()?;
        let len = usize::from(self.byte()?);
        let key = self.take(len)?;
        let legal = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
        if !(1..=DIALOG_KEY).contains(&len) || !key.iter().all(legal) {
            return Err(failed(format!(
                "a key is 1 to {DIALOG_KEY} ASCII letters, digits or `_`"
            )));
        }
        let key = String::from_utf8_lossy(key).into_owned();
        let label = self.text()?;
        let kind = match kind {
            0 => self.text_field()?,
            1 => InputKind::Boolean {
                initial: self.flag()?,
            },
            2 => self.options()?,
            3 => self.slider()?,
            n => return Err(failed(format!("there is no input of kind {n}"))),
        };
        Ok(DialogInput { key, label, kind })
    }

    fn options(&mut self) -> Result<InputKind, ContractError> {
        let mut used = BTreeSet::new();
        let options = self.list(DIALOG_OPTIONS, "options", |r| {
            let id = r.string()?;
            if id.is_empty() || id.len() > DIALOG_KEY || !used.insert(id.clone()) {
                return Err(failed(format!("`{id}` is no ID of an option")));
            }
            Ok((id, r.text()?))
        })?;
        let initial = usize::from(self.byte()?);
        if options.is_empty() || initial >= options.len() {
            return Err(failed(
                "a choice needs an option, and the initial one must be among them",
            ));
        }
        Ok(InputKind::Choice { options, initial })
    }

    fn text_field(&mut self) -> Result<InputKind, ContractError> {
        let max_length = self.short()?;
        if !(1..=DIALOG_TEXT).contains(&max_length) {
            return Err(failed(format!(
                "a text input takes 1 to {DIALOG_TEXT} characters"
            )));
        }
        let initial = self.string()?;
        if initial.encode_utf16().count() > usize::from(max_length) {
            return Err(failed("the initial text is longer than the input takes"));
        }
        let multiline = self.flag()?.then(|| self.multiline()).transpose()?;
        let lines = multiline.and_then(|m| m.max_lines).map_or(1, usize::from);
        if multiline.is_none_or(|m| m.max_lines.is_some()) && initial.split('\n').count() > lines {
            return Err(failed(
                "the initial text has more lines than the input takes",
            ));
        }
        Ok(InputKind::Text {
            initial,
            max_length,
            multiline,
        })
    }

    fn multiline(&mut self) -> Result<Multiline, ContractError> {
        let (max_lines, height) = (self.byte()?, self.short()?);
        if max_lines > DIALOG_LINES || height > DIALOG_HEIGHT {
            return Err(failed(format!(
                "a text input takes at most {DIALOG_LINES} lines and {DIALOG_HEIGHT} pixels"
            )));
        }
        Ok(Multiline {
            max_lines: (max_lines > 0).then_some(max_lines),
            height: (height > 0).then_some(height),
        })
    }

    fn slider(&mut self) -> Result<InputKind, ContractError> {
        let (start, end) = (self.number()?, self.number()?);
        let (step, initial) = (self.number()?, self.number()?);
        if start >= end || step < 0.0 || !(start..=end).contains(&initial) {
            return Err(failed(
                "a slider needs start below end, a step of 0 or more and its initial value between",
            ));
        }
        Ok(InputKind::Number {
            start,
            end,
            step: (step > 0.0).then_some(step),
            initial,
        })
    }
}
