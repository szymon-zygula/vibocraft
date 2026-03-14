use bincode::{deserialize, serialize};
use serde::{Deserialize, Serialize};

use vc_model::{FlatWorldParams, PlayerCommand, PlayerId, PlayerSnapshot, WorldDescriptor};

pub const WORLD_PROTOCOL_ID: u64 = 0x5649_424f_4352_4146;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientMessage {
    Join,
    Input(PlayerCommand),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServerMessage {
    Welcome {
        player_id: PlayerId,
        world: WorldDescriptor,
        params: FlatWorldParams,
    },
    Snapshot(SnapshotEnvelope),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotEnvelope {
    pub tick: u64,
    pub players: Vec<PlayerSnapshot>,
}

#[derive(Debug, Clone)]
pub struct VoxelChannelConfig {
    pub server_channels_config: Vec<renet::ChannelConfig>,
    pub client_channels_config: Vec<renet::ChannelConfig>,
}

impl Default for VoxelChannelConfig {
    fn default() -> Self {
        use renet::{ChannelConfig, SendType};

        Self {
            server_channels_config: vec![
                ChannelConfig {
                    channel_id: super::ServerChannel::Snapshots as u8,
                    max_memory_usage_bytes: 8 * 1024 * 1024,
                    send_type: SendType::Unreliable,
                },
                ChannelConfig {
                    channel_id: super::ServerChannel::Session as u8,
                    max_memory_usage_bytes: 2 * 1024 * 1024,
                    send_type: SendType::ReliableOrdered {
                        resend_time: std::time::Duration::from_millis(120),
                    },
                },
            ],
            client_channels_config: vec![
                ChannelConfig {
                    channel_id: super::ClientChannel::Inputs as u8,
                    max_memory_usage_bytes: 2 * 1024 * 1024,
                    send_type: SendType::Unreliable,
                },
                ChannelConfig {
                    channel_id: super::ClientChannel::Session as u8,
                    max_memory_usage_bytes: 2 * 1024 * 1024,
                    send_type: SendType::ReliableOrdered {
                        resend_time: std::time::Duration::from_millis(120),
                    },
                },
            ],
        }
    }
}

impl VoxelChannelConfig {
    pub fn connection_config(&self) -> renet::ConnectionConfig {
        renet::ConnectionConfig {
            available_bytes_per_tick: 1024 * 1024,
            server_channels_config: self.server_channels_config.clone(),
            client_channels_config: self.client_channels_config.clone(),
        }
    }
}

impl ClientMessage {
    pub fn encode(&self) -> Vec<u8> {
        serialize(self).expect("client message should serialize")
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, bincode::Error> {
        deserialize(bytes)
    }
}

impl ServerMessage {
    pub fn encode(&self) -> Vec<u8> {
        serialize(self).expect("server message should serialize")
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, bincode::Error> {
        deserialize(bytes)
    }
}
