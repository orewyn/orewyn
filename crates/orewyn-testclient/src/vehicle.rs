//! What a player who steers a vehicle sends.

use crate::protocol::generated::play::serverbound::{MoveVehicle, PaddleBoat};
use crate::protocol::generated::types::{PositionAndRotation, Vec3d};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

impl TestClient {
    /// Says where the vehicle that the client steers is now, as vanilla's client does.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn move_vehicle(
        &mut self,
        (x, y, z): (f64, f64, f64),
        yaw: f32,
    ) -> Result<(), ClientError> {
        self.send_packet(&MoveVehicle {
            moving_to: PositionAndRotation {
                position: Vec3d { x, y, z },
                y_rot: yaw,
                x_rot: 0.0,
            },
            on_ground: false,
        })
        .await
    }

    /// Moves the paddles of the boat that the client steers.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn paddle(&mut self, left: bool, right: bool) -> Result<(), ClientError> {
        self.send_packet(&PaddleBoat { left, right }).await
    }
}
