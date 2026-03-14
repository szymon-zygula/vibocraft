use std::{
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, SystemTime},
};

use anyhow::Context;
use crossbeam_channel::{Receiver, Sender, unbounded};
use renet::RenetClient;
use renet_netcode::{ClientAuthentication, NetcodeClientTransport};
use tracing::{debug, warn};

use vc_model::{FlatWorldParams, PlayerCommand, PlayerId, PlayerSnapshot, WorldDescriptor};
use vc_protocol::{
    ClientChannel, ClientMessage, ServerChannel, ServerMessage, SnapshotEnvelope,
    VoxelChannelConfig, WORLD_PROTOCOL_ID,
};

#[derive(Debug, Clone)]
pub struct ClientConfig {
    pub server_addr: SocketAddr,
    pub tick_rate_hz: u16,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            server_addr: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 5000)),
            tick_rate_hz: 60,
        }
    }
}

#[derive(Debug, Clone)]
pub enum ClientEvent {
    Welcome {
        player_id: PlayerId,
        world: WorldDescriptor,
        params: FlatWorldParams,
    },
    Snapshot(SnapshotEnvelope),
}

pub trait SnapshotPresentationStrategy: Send + Sync + 'static {
    fn resolve(&mut self, newest: &PlayerSnapshot) -> PlayerSnapshot;
}

#[derive(Default)]
pub struct LatestSnapshotStrategy;

impl SnapshotPresentationStrategy for LatestSnapshotStrategy {
    fn resolve(&mut self, newest: &PlayerSnapshot) -> PlayerSnapshot {
        newest.clone()
    }
}

pub struct ClientBridge {
    pub channels: ClientChannels,
    shutdown: Arc<AtomicBool>,
    join: Option<JoinHandle<anyhow::Result<()>>>,
}

#[derive(Clone)]
pub struct ClientChannels {
    pub command_tx: Sender<PlayerCommand>,
    pub event_rx: Receiver<ClientEvent>,
}

impl ClientBridge {
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);

        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for ClientBridge {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub fn start_client_thread(config: ClientConfig) -> anyhow::Result<ClientBridge> {
    let (command_tx, command_rx) = unbounded();
    let (event_tx, event_rx) = unbounded();
    let shutdown = Arc::new(AtomicBool::new(false));
    let thread_shutdown = shutdown.clone();
    let join = thread::Builder::new()
        .name("vc-client-net".to_string())
        .spawn(move || client_loop(config, command_rx, event_tx, thread_shutdown))
        .context("spawn client networking thread")?;

    Ok(ClientBridge {
        channels: ClientChannels {
            command_tx,
            event_rx,
        },
        shutdown,
        join: Some(join),
    })
}

fn client_loop(
    config: ClientConfig,
    command_rx: Receiver<PlayerCommand>,
    event_tx: Sender<ClientEvent>,
    shutdown: Arc<AtomicBool>,
) -> anyhow::Result<()> {
    let socket = UdpSocket::bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)))
        .context("bind client UDP socket")?;
    socket
        .set_nonblocking(true)
        .context("make client UDP socket nonblocking")?;

    let current_time = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .context("read system time for client transport")?;
    let authentication = ClientAuthentication::Unsecure {
        protocol_id: WORLD_PROTOCOL_ID,
        client_id: current_time.as_nanos() as u64,
        server_addr: config.server_addr,
        user_data: None,
    };

    let channel_config = VoxelChannelConfig::default();
    let mut client = RenetClient::new(channel_config.connection_config());
    let mut transport = NetcodeClientTransport::new(current_time, authentication, socket)
        .context("create client transport")?;

    let tick = Duration::from_secs_f64(1.0 / config.tick_rate_hz as f64);
    let mut joined = false;

    while !shutdown.load(Ordering::Relaxed) {
        client.update(tick);
        transport
            .update(tick, &mut client)
            .context("update client transport")?;

        if client.is_connected() && !joined {
            client.send_message(ClientChannel::Session as u8, ClientMessage::Join.encode());
            joined = true;
        }

        while let Ok(command) = command_rx.try_recv() {
            if client.is_connected() {
                client.send_message(
                    ClientChannel::Inputs as u8,
                    ClientMessage::Input(command).encode(),
                );
            }
        }

        while let Some(message) = client.receive_message(ServerChannel::Session as u8) {
            match ServerMessage::decode(&message) {
                Ok(ServerMessage::Welcome {
                    player_id,
                    world,
                    params,
                }) => {
                    let _ = event_tx.send(ClientEvent::Welcome {
                        player_id,
                        world,
                        params,
                    });
                }
                Ok(ServerMessage::Snapshot(snapshot)) => {
                    let _ = event_tx.send(ClientEvent::Snapshot(snapshot));
                }
                Err(error) => warn!("ignoring invalid session message: {error}"),
            }
        }

        while let Some(message) = client.receive_message(ServerChannel::Snapshots as u8) {
            match ServerMessage::decode(&message) {
                Ok(ServerMessage::Snapshot(snapshot)) => {
                    let _ = event_tx.send(ClientEvent::Snapshot(snapshot));
                }
                Ok(ServerMessage::Welcome {
                    player_id,
                    world,
                    params,
                }) => {
                    let _ = event_tx.send(ClientEvent::Welcome {
                        player_id,
                        world,
                        params,
                    });
                }
                Err(error) => warn!("ignoring invalid snapshot message: {error}"),
            }
        }

        transport
            .send_packets(&mut client)
            .context("send client packets")?;
        debug!(connected = client.is_connected(), "client net tick");
        thread::sleep(tick);
    }

    transport.disconnect();
    Ok(())
}
