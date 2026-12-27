//! What entity events tell a client about itself: its operator level and its debug screen.

use crate::protocol::marker;

use super::Control;
use crate::edge::{error::EdgeError, io::Io};

impl Control {
    pub(super) async fn tell_operator_level(
        &self,
        io: &mut Io<marker::Play>,
    ) -> Result<(), EdgeError> {
        crate::edge::states::operator::tell(io, self.entity_id, self.operator_level).await
    }

    pub(super) async fn set_operator_level(
        &mut self,
        io: &mut Io<marker::Play>,
        level: u8,
    ) -> Result<(), EdgeError> {
        self.operator_level = level;
        self.tell_operator_level(io).await
    }

    pub(super) async fn set_reduced_debug(
        &self,
        io: &mut Io<marker::Play>,
        reduced: bool,
    ) -> Result<(), EdgeError> {
        crate::edge::states::operator::reduced_debug(io, self.entity_id, reduced).await
    }
}
