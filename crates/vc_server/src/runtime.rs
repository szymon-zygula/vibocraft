use std::{
    collections::HashMap,
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, SystemTime},
};

use anyhow::Context;
use renet::{ClientId, RenetServer, ServerEvent};
use renet_netcode::{
    NetcodeServerTransport, ServerAuthentication, ServerConfig as NetcodeServerConfig,
};
use tracing::{debug, info, warn};

use vc_model::{FlatWorldParams, PlayerCommand, PlayerSnapshot, World};
use vc_protocol::{
    ClientChannel, ClientMessage, ServerChannel, ServerMessage, SnapshotEnvelope,
    VoxelChannelConfig, WORLD_PROTOCOL_ID,
};

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub bind_addr: SocketAddr,
    pub tick_rate_hz: u16,
    pub max_clients: usize,
    pub world: FlatWorldParams,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 5000)),
            tick_rate_hz: 30,
            max_clients: 8,
            world: FlatWorldParams::default(),
        }
    }
}

pub struct ServerThread {
    shutdown: Arc<AtomicBool>,
    join: Option<JoinHandle<anyhow::Result<()>>>,
}

impl ServerThread {
    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);

        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

impl Drop for ServerThread {
    fn drop(&mut self) {
        self.shutdown();
    }
}

pub fn start_server_thread(config: ServerConfig) -> anyhow::Result<ServerThread> {
    let shutdown = Arc::new(AtomicBool::new(false));
    let thread_shutdown = shutdown.clone();
    let join = thread::Builder::new()
        .name("vc-server".to_string())
        .spawn(move || server_loop(config, thread_shutdown))
        .context("spawn server thread")?;

    Ok(ServerThread {
        shutdown,
        join: Some(join),
    })
}

#[derive(Debug, Clone, Default)]
struct PlayerControllerState {
    jump_buffer_seconds: f32,
    coyote_time_seconds: f32,
}

fn server_loop(config: ServerConfig, shutdown: Arc<AtomicBool>) -> anyhow::Result<()> {
    let socket = UdpSocket::bind(config.bind_addr).context("bind server UDP socket")?;
    socket
        .set_nonblocking(true)
        .context("make server UDP socket nonblocking")?;

    let current_time = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .context("read system time for server transport")?;
    let server_config = NetcodeServerConfig {
        current_time,
        max_clients: config.max_clients,
        protocol_id: WORLD_PROTOCOL_ID,
        public_addresses: vec![config.bind_addr],
        authentication: ServerAuthentication::Unsecure,
    };
    let channel_config = VoxelChannelConfig::default();
    let mut server = RenetServer::new(channel_config.connection_config());
    let mut transport =
        NetcodeServerTransport::new(server_config, socket).context("create server transport")?;

    let world = World::generate_flat(config.world);
    let mut players: HashMap<ClientId, PlayerSnapshot> = HashMap::new();
    let mut controller_states: HashMap<ClientId, PlayerControllerState> = HashMap::new();
    let mut pending_commands: HashMap<ClientId, PlayerCommand> = HashMap::new();
    let tick = Duration::from_secs_f64(1.0 / config.tick_rate_hz as f64);
    let mut tick_index = 0_u64;

    info!(addr = %config.bind_addr, "server started");

    while !shutdown.load(Ordering::Relaxed) {
        server.update(tick);
        transport
            .update(tick, &mut server)
            .context("update server transport")?;

        while let Some(event) = server.get_event() {
            match event {
                ServerEvent::ClientConnected { client_id } => {
                    players.entry(client_id).or_insert_with(|| {
                        PlayerSnapshot::new(
                            client_id,
                            glam::Vec3::new(
                                config.world.width_blocks as f32 * 0.5,
                                config.world.ground_height as f32 + 1.5,
                                config.world.depth_blocks as f32 * 0.5,
                            ),
                        )
                    });
                    controller_states.entry(client_id).or_default();

                    server.send_message(
                        client_id,
                        ServerChannel::Session as u8,
                        ServerMessage::Welcome {
                            player_id: client_id,
                            world: world.descriptor(),
                            params: config.world,
                        }
                        .encode(),
                    );
                    info!(%client_id, "client connected");
                }
                ServerEvent::ClientDisconnected { client_id, reason } => {
                    players.remove(&client_id);
                    controller_states.remove(&client_id);
                    pending_commands.remove(&client_id);
                    info!(%client_id, ?reason, "client disconnected");
                }
            }
        }

        for client_id in server.clients_id() {
            while let Some(message) =
                server.receive_message(client_id, ClientChannel::Session as u8)
            {
                match ClientMessage::decode(&message) {
                    Ok(ClientMessage::Join) => {
                        debug!(%client_id, "join acknowledged");
                    }
                    Ok(ClientMessage::Input(command)) => {
                        pending_commands.insert(client_id, command);
                    }
                    Err(error) => warn!(%client_id, "invalid session message: {error}"),
                }
            }

            while let Some(message) = server.receive_message(client_id, ClientChannel::Inputs as u8)
            {
                match ClientMessage::decode(&message) {
                    Ok(ClientMessage::Input(command)) => {
                        pending_commands.insert(client_id, command);
                    }
                    Ok(ClientMessage::Join) => {}
                    Err(error) => warn!(%client_id, "invalid input message: {error}"),
                }
            }
        }

        let delta_seconds = tick.as_secs_f32();
        for (client_id, snapshot) in &mut players {
            let command = pending_commands.get(client_id).copied().unwrap_or_default();
            let controller = controller_states.entry(*client_id).or_default();
            apply_player_command(snapshot, controller, command, delta_seconds, &config.world);
        }

        let envelope = SnapshotEnvelope {
            tick: tick_index,
            players: players.values().cloned().collect(),
        };

        for client_id in server.clients_id() {
            server.send_message(
                client_id,
                ServerChannel::Snapshots as u8,
                ServerMessage::Snapshot(envelope.clone()).encode(),
            );
        }

        transport.send_packets(&mut server);
        tick_index += 1;
        thread::sleep(tick);
    }

    Ok(())
}

fn apply_player_command(
    snapshot: &mut PlayerSnapshot,
    controller: &mut PlayerControllerState,
    command: PlayerCommand,
    delta_seconds: f32,
    world: &FlatWorldParams,
) {
    const MOVE_SPEED: f32 = 6.0;
    const JUMP_SPEED: f32 = 7.5;
    const GRAVITY: f32 = 20.0;
    const JUMP_BUFFER_SECONDS: f32 = 0.15;
    const COYOTE_TIME_SECONDS: f32 = 0.10;

    let yaw = glam::Quat::from_rotation_y(command.yaw);
    let pitch = glam::Quat::from_rotation_x(command.pitch);
    snapshot.orientation = yaw * pitch;

    let local = glam::Vec3::new(command.movement.x, 0.0, command.movement.z);
    let world_direction = (yaw * local).normalize_or_zero();
    snapshot.velocity.x = world_direction.x * MOVE_SPEED;
    snapshot.velocity.z = world_direction.z * MOVE_SPEED;

    controller.jump_buffer_seconds =
        (controller.jump_buffer_seconds - delta_seconds).max(0.0);
    if command.jump {
        controller.jump_buffer_seconds = JUMP_BUFFER_SECONDS;
    }

    if snapshot.on_ground {
        controller.coyote_time_seconds = COYOTE_TIME_SECONDS;
    } else {
        controller.coyote_time_seconds =
            (controller.coyote_time_seconds - delta_seconds).max(0.0);
    }

    if controller.jump_buffer_seconds > 0.0
        && (snapshot.on_ground || controller.coyote_time_seconds > 0.0)
    {
        snapshot.velocity.y = JUMP_SPEED;
        snapshot.on_ground = false;
        controller.jump_buffer_seconds = 0.0;
        controller.coyote_time_seconds = 0.0;
    } else if !snapshot.on_ground {
        snapshot.velocity.y -= GRAVITY * delta_seconds;
    }

    snapshot.position += snapshot.velocity * delta_seconds;

    let floor_height = world.ground_height as f32;
    if snapshot.position.y <= floor_height + 1.5 {
        snapshot.position.y = floor_height + 1.5;
        snapshot.velocity.y = 0.0;
        snapshot.on_ground = true;
        controller.coyote_time_seconds = COYOTE_TIME_SECONDS;
    }

    let max_x = world.width_blocks as f32 - 1.0;
    let max_z = world.depth_blocks as f32 - 1.0;
    snapshot.position.x = snapshot.position.x.clamp(1.0, max_x);
    snapshot.position.z = snapshot.position.z.clamp(1.0, max_z);
}
