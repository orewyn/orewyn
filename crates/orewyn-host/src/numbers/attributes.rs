//! The records of attribute modifiers.

use wasmtime::component::{ComponentType, Lift, Lower};

use crate::model::{AttributeModifier, BodyChange, Operation, full_id};
use crate::plugin::contracts::ContractError;
use crate::plugin::host::host_players::add_modifier;

#[expect(clippy::enum_variant_names, reason = "the cases of the WIT enum")]
#[derive(ComponentType, Lift, Lower, Clone, Copy)]
#[component(enum)]
#[repr(u8)]
pub(super) enum OperationRow {
    #[component(name = "add-value")]
    AddValue,
    #[component(name = "add-multiplied-base")]
    AddMultipliedBase,
    #[component(name = "add-multiplied-total")]
    AddMultipliedTotal,
}

#[derive(ComponentType, Lift, Lower)]
#[component(record)]
pub(super) struct ModifierRow {
    id: String,
    amount: f64,
    operation: OperationRow,
}

impl ModifierRow {
    /// The change that adds it to the attribute `name`, if both are valid.
    pub(super) fn added_to(&self, name: &str) -> Result<BodyChange, ContractError> {
        let operation = match self.operation {
            OperationRow::AddValue => Operation::AddValue,
            OperationRow::AddMultipliedBase => Operation::AddMultipliedBase,
            OperationRow::AddMultipliedTotal => Operation::AddMultipliedTotal,
        };
        add_modifier(name, &self.id, self.amount, operation)
    }
}

impl From<&AttributeModifier> for ModifierRow {
    fn from(modifier: &AttributeModifier) -> Self {
        let operation = match modifier.operation {
            Operation::AddValue => OperationRow::AddValue,
            Operation::AddMultipliedBase => OperationRow::AddMultipliedBase,
            Operation::AddMultipliedTotal => OperationRow::AddMultipliedTotal,
        };
        Self {
            id: full_id(&modifier.id),
            amount: modifier.amount,
            operation,
        }
    }
}
