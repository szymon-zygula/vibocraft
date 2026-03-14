use std::f32::consts::TAU;

use bevy::{
    app::AppExit,
    audio::{AudioPlayer, PlaybackSettings},
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    input::mouse::AccumulatedMouseMotion,
    mesh::Indices,
    prelude::*,
    render::render_resource::PrimitiveTopology,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use crossbeam_channel::{Receiver, Sender};

use vc_assets::AtlasManifest;
use vc_client::{
    ClientChannels, ClientEvent, LatestSnapshotStrategy, SnapshotPresentationStrategy,
};
use vc_model::{FlatWorldParams, PlayerCommand, PlayerId, PlayerSnapshot, World};

use crate::mesh::{ChunkMesher, VisibleFaceMesher};

pub struct VoxelClientPlugin {
    config: VoxelClientPluginConfig,
    channels: ClientChannels,
}

#[derive(Clone)]
pub struct VoxelClientPluginConfig {
    pub asset_root: std::path::PathBuf,
}

impl VoxelClientPlugin {
    pub fn new(config: VoxelClientPluginConfig, channels: ClientChannels) -> Self {
        Self { config, channels }
    }
}

impl Plugin for VoxelClientPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FrameTimeDiagnosticsPlugin::default())
            .insert_resource(ClearColor(Color::srgb(0.46, 0.72, 0.98)))
            .insert_resource(NetworkBridge {
                command_tx: self.channels.command_tx.clone(),
                event_rx: self.channels.event_rx.clone(),
            })
            .insert_resource(SceneState::default())
            .insert_resource(InputState::default())
            .insert_resource(MenuState::default())
            .insert_resource(LocalPredictionState::default())
            .insert_resource(CursorState::default())
            .insert_resource(ViewModelState::default())
            .insert_resource(AudioState::default())
            .insert_resource(AtlasResource::from_root(&self.config.asset_root))
            .insert_resource(SnapshotPresenter {
                strategy: Box::<LatestSnapshotStrategy>::default(),
            })
            .add_systems(Startup, (configure_window, setup_scene))
            .add_systems(
                Update,
                (
                    toggle_menu_on_escape,
                    handle_menu_buttons,
                    update_menu_visibility,
                    sync_cursor_state,
                    collect_local_input,
                    drain_network_events,
                    update_local_prediction,
                    apply_fov_setting,
                    update_camera_from_state,
                    animate_viewmodel_arm,
                    play_motion_audio,
                    update_debug_overlay,
                )
                    .chain(),
            );
    }
}

#[derive(Resource, Clone)]
struct NetworkBridge {
    command_tx: Sender<PlayerCommand>,
    event_rx: Receiver<ClientEvent>,
}

#[derive(Resource)]
struct SnapshotPresenter {
    strategy: Box<dyn SnapshotPresentationStrategy>,
}

#[derive(Resource)]
struct AtlasResource {
    manifest: AtlasManifest,
    texture_path: String,
}

impl AtlasResource {
    fn from_root(root: &std::path::Path) -> Self {
        let manifest = vc_assets::ensure_generated_assets(root).expect("assets should generate");
        let texture_path = manifest.atlas_path.clone();
        Self {
            manifest,
            texture_path,
        }
    }
}

#[derive(Resource, Default)]
struct SceneState {
    local_player: Option<PlayerId>,
    latest_snapshot: Option<vc_protocol::SnapshotEnvelope>,
    latest_local_player: Option<PlayerSnapshot>,
    world_params: Option<FlatWorldParams>,
    world_spawned: bool,
}

#[derive(Resource)]
struct InputState {
    yaw: f32,
    pitch: f32,
    sequence: u32,
    movement: Vec3,
    jump_buffer_seconds: f32,
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: -0.15,
            sequence: 0,
            movement: Vec3::ZERO,
            jump_buffer_seconds: 0.0,
        }
    }
}

#[derive(Resource, Default)]
struct LocalPredictionState {
    player: Option<PlayerSnapshot>,
    coyote_time_seconds: f32,
    last_server_tick: Option<u64>,
}

#[derive(Resource)]
struct MenuState {
    open: bool,
    settings_open: bool,
    fov_degrees: f32,
}

impl Default for MenuState {
    fn default() -> Self {
        Self {
            open: false,
            settings_open: false,
            fov_degrees: 75.0,
        }
    }
}

#[derive(Resource, Default)]
struct CursorState {
    engaged: bool,
}

#[derive(Resource, Default)]
struct ViewModelState {
    walk_cycle: f32,
    strike_cycle: f32,
    strike_blend: f32,
}

#[derive(Resource, Default)]
struct AudioState {
    handles_loaded: bool,
    step_handle: Option<Handle<AudioSource>>,
    jump_handle: Option<Handle<AudioSource>>,
    land_handle: Option<Handle<AudioSource>>,
    was_grounded: Option<bool>,
    footstep_cooldown: f32,
}

#[derive(Component)]
struct PlayerCamera;

#[derive(Component)]
struct ViewModelArm;

#[derive(Component)]
struct DebugOverlay;

#[derive(Component)]
struct PauseMenuRoot;

#[derive(Component)]
struct SettingsPanel;

#[derive(Component)]
struct FovValueText;

#[derive(Component, Clone, Copy)]
enum MenuAction {
    Return,
    Settings,
    Exit,
    FovDown,
    FovUp,
}

fn configure_window(mut window: Single<&mut Window, With<PrimaryWindow>>) {
    window.title = "Vibocraft Prototype".to_string();
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    menu_state: Res<MenuState>,
) {
    let arm_mesh = meshes.add(build_viewmodel_arm_mesh());
    let arm_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.91, 0.73, 0.58),
        perceptual_roughness: 0.95,
        metallic: 0.0,
        unlit: true,
        ..default()
    });

    commands
        .spawn((
            Camera3d::default(),
            Projection::Perspective(PerspectiveProjection {
                fov: menu_state.fov_degrees.to_radians(),
                ..default()
            }),
            Transform::from_xyz(8.0, 8.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
            PlayerCamera,
        ))
        .with_children(|parent| {
            parent.spawn((
                Mesh3d(arm_mesh),
                MeshMaterial3d(arm_material),
                base_viewmodel_transform(),
                ViewModelArm,
            ));
        });

    commands.spawn((
        Text::new("Connecting..."),
        Node {
            position_type: PositionType::Absolute,
            top: px(12),
            left: px(12),
            ..default()
        },
        DebugOverlay,
    ));

    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.05, 0.08, 0.12, 0.76)),
            Visibility::Hidden,
            PauseMenuRoot,
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    Node {
                        width: px(420),
                        padding: UiRect::all(px(24)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(14),
                        align_items: AlignItems::Center,
                        border_radius: BorderRadius::all(px(14)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.12, 0.16, 0.22, 0.95)),
                ))
                .with_children(|parent| {
                    parent.spawn(Text::new("PAUSED"));
                    spawn_menu_button(parent, "RETURN", MenuAction::Return);
                    spawn_menu_button(parent, "SETTINGS", MenuAction::Settings);
                    spawn_menu_button(parent, "EXIT", MenuAction::Exit);

                    parent
                        .spawn((
                            Node {
                                width: percent(100),
                                padding: UiRect::top(px(12)),
                                flex_direction: FlexDirection::Column,
                                row_gap: px(10),
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            Visibility::Hidden,
                            SettingsPanel,
                        ))
                        .with_children(|parent| {
                            parent.spawn(Text::new("SETTINGS"));
                            parent.spawn(Text::new("FOV"));
                            parent
                                .spawn(Node {
                                    flex_direction: FlexDirection::Row,
                                    column_gap: px(12),
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_children(|parent| {
                                    spawn_menu_button(parent, "-", MenuAction::FovDown);
                                    parent.spawn((
                                        Text::new(format!("{:.0}", menu_state.fov_degrees)),
                                        FovValueText,
                                    ));
                                    spawn_menu_button(parent, "+", MenuAction::FovUp);
                                });
                        });
                });
        });
}

fn spawn_menu_button(parent: &mut ChildSpawnerCommands, label: &str, action: MenuAction) {
    parent
        .spawn((
            Button,
            Node {
                width: px(220),
                height: px(48),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(10)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.18, 0.27, 0.35)),
            action,
        ))
        .with_children(|parent| {
            parent.spawn(Text::new(label));
        });
}

fn toggle_menu_on_escape(keyboard: Res<ButtonInput<KeyCode>>, mut menu_state: ResMut<MenuState>) {
    if keyboard.just_pressed(KeyCode::Escape) {
        menu_state.open = !menu_state.open;
        if !menu_state.open {
            menu_state.settings_open = false;
        }
    }
}

fn handle_menu_buttons(
    mut interactions: Query<
        (&Interaction, &MenuAction, &mut BackgroundColor),
        (Changed<Interaction>, With<Button>),
    >,
    mut menu_state: ResMut<MenuState>,
    mut app_exit: MessageWriter<AppExit>,
) {
    for (interaction, action, mut color) in &mut interactions {
        match *interaction {
            Interaction::Pressed => {
                *color = BackgroundColor(Color::srgb(0.32, 0.48, 0.60));

                match action {
                    MenuAction::Return => {
                        menu_state.open = false;
                        menu_state.settings_open = false;
                    }
                    MenuAction::Settings => {
                        menu_state.settings_open = !menu_state.settings_open;
                    }
                    MenuAction::Exit => {
                        app_exit.write(AppExit::Success);
                    }
                    MenuAction::FovDown => {
                        menu_state.fov_degrees = (menu_state.fov_degrees - 5.0).clamp(45.0, 110.0);
                    }
                    MenuAction::FovUp => {
                        menu_state.fov_degrees = (menu_state.fov_degrees + 5.0).clamp(45.0, 110.0);
                    }
                }
            }
            Interaction::Hovered => {
                *color = BackgroundColor(Color::srgb(0.24, 0.36, 0.46));
            }
            Interaction::None => {
                *color = BackgroundColor(Color::srgb(0.18, 0.27, 0.35));
            }
        }
    }
}

fn update_menu_visibility(
    menu_state: Res<MenuState>,
    mut menu_root: Single<&mut Visibility, With<PauseMenuRoot>>,
    mut settings_panel: Single<&mut Visibility, (With<SettingsPanel>, Without<PauseMenuRoot>)>,
    mut fov_text: Single<&mut Text, With<FovValueText>>,
) {
    **menu_root = if menu_state.open {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    **settings_panel = if menu_state.open && menu_state.settings_open {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    **fov_text = Text::new(format!("{:.0}", menu_state.fov_degrees));
}

fn sync_cursor_state(
    mouse: Res<ButtonInput<MouseButton>>,
    menu_state: Res<MenuState>,
    mut cursor_state: ResMut<CursorState>,
    mut window: Single<(&mut Window, &mut CursorOptions), With<PrimaryWindow>>,
) {
    if menu_state.open {
        window.1.visible = true;
        window.1.grab_mode = CursorGrabMode::None;
        return;
    }

    if mouse.just_pressed(MouseButton::Left) {
        cursor_state.engaged = true;
    }

    if cursor_state.engaged {
        window.1.visible = false;
        window.1.grab_mode = CursorGrabMode::Locked;
    } else {
        window.1.visible = true;
        window.1.grab_mode = CursorGrabMode::None;
    }
}

fn drain_network_events(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
    bridge: Res<NetworkBridge>,
    atlas: Res<AtlasResource>,
    mut scene: ResMut<SceneState>,
    mut presenter: ResMut<SnapshotPresenter>,
) {
    while let Ok(event) = bridge.event_rx.try_recv() {
        match event {
            ClientEvent::Welcome {
                player_id,
                world: _,
                params,
            } => {
                scene.local_player = Some(player_id);
                scene.world_params = Some(params);

                if !scene.world_spawned {
                    spawn_world(
                        &mut commands,
                        &mut meshes,
                        &mut materials,
                        &asset_server,
                        &atlas,
                        params,
                    );
                    scene.world_spawned = true;
                }
            }
            ClientEvent::Snapshot(snapshot) => {
                let players: Vec<_> = snapshot
                    .players
                    .iter()
                    .map(|player| presenter.strategy.resolve(player))
                    .collect();
                scene.latest_local_player = scene.local_player.and_then(|player_id| {
                    players
                        .iter()
                        .find(|player| player.id == player_id)
                        .cloned()
                });
                scene.latest_snapshot = Some(vc_protocol::SnapshotEnvelope {
                    tick: snapshot.tick,
                    players,
                });
            }
        }
    }
}

fn spawn_world(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    atlas: &AtlasResource,
    params: FlatWorldParams,
) {
    let world = World::generate_flat(params);
    let mesher = VisibleFaceMesher;
    let texture = asset_server.load(&atlas.texture_path);
    let material = materials.add(StandardMaterial {
        base_color_texture: Some(texture),
        unlit: true,
        ..default()
    });

    for chunk in world.chunks() {
        if let Some(mesh) = mesher.build_chunk_mesh(&world, chunk, &atlas.manifest) {
            commands.spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(material.clone()),
                Transform::default(),
            ));
        }
    }
}

fn collect_local_input(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    menu_state: Res<MenuState>,
    mut input_state: ResMut<InputState>,
    bridge: Res<NetworkBridge>,
) {
    let mut movement = Vec3::ZERO;

    if !menu_state.open {
        if keyboard.pressed(KeyCode::KeyW) {
            movement.z -= 1.0;
        }
        if keyboard.pressed(KeyCode::KeyS) {
            movement.z += 1.0;
        }
        if keyboard.pressed(KeyCode::KeyA) {
            movement.x -= 1.0;
        }
        if keyboard.pressed(KeyCode::KeyD) {
            movement.x += 1.0;
        }

        let look_sensitivity = 0.0025 * time.delta_secs() * 60.0;
        input_state.yaw -= mouse_motion.delta.x * look_sensitivity;
        input_state.pitch -= mouse_motion.delta.y * look_sensitivity;
        input_state.pitch = input_state.pitch.clamp(-1.54, 1.54);

        if keyboard.pressed(KeyCode::Space) {
            input_state.jump_buffer_seconds = 0.15;
        }
    }

    let jump = input_state.jump_buffer_seconds > 0.0;
    input_state.jump_buffer_seconds = (input_state.jump_buffer_seconds - time.delta_secs()).max(0.0);
    input_state.sequence = input_state.sequence.wrapping_add(1);
    input_state.movement = movement.normalize_or_zero();

    let command = PlayerCommand {
        sequence: input_state.sequence,
        movement: input_state.movement,
        yaw: input_state.yaw,
        pitch: input_state.pitch,
        jump,
    };

    let _ = bridge.command_tx.send(command);
}

fn animate_viewmodel_arm(
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    menu_state: Res<MenuState>,
    prediction: Res<LocalPredictionState>,
    mut viewmodel_state: ResMut<ViewModelState>,
    arm: Single<&mut Transform, With<ViewModelArm>>,
) {
    let mut transform = arm.into_inner();
    let mut base = base_viewmodel_transform();
    let dt = time.delta_secs();
    let player = prediction.player.as_ref();
    let horizontal_speed = player
        .map(|player| Vec2::new(player.velocity.x, player.velocity.z).length())
        .unwrap_or(0.0);
    let grounded = player.map(|player| player.on_ground).unwrap_or(false);
    let walking = grounded && horizontal_speed > 0.15;

    if walking {
        viewmodel_state.walk_cycle =
            (viewmodel_state.walk_cycle + dt * (7.5 + horizontal_speed * 0.35)) % TAU;
    }

    let bob_amount = if walking {
        (horizontal_speed / 6.0).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let bob_x = viewmodel_state.walk_cycle.sin() * 0.035 * bob_amount;
    let bob_y = (viewmodel_state.walk_cycle * 2.0).sin().abs() * -0.028 * bob_amount;
    let bob_roll = viewmodel_state.walk_cycle.sin() * 0.045 * bob_amount;

    if !menu_state.open && mouse.pressed(MouseButton::Left) {
        viewmodel_state.strike_blend = (viewmodel_state.strike_blend + dt * 8.0).min(1.0);
        viewmodel_state.strike_cycle = (viewmodel_state.strike_cycle + dt * 5.5) % 1.0;
    } else {
        viewmodel_state.strike_blend = (viewmodel_state.strike_blend - dt * 10.0).max(0.0);
        if viewmodel_state.strike_blend <= f32::EPSILON {
            viewmodel_state.strike_cycle = 0.0;
        }
    }

    let strike_wave =
        ((viewmodel_state.strike_cycle * TAU).sin() * 0.5 + 0.5).powf(1.8) * viewmodel_state.strike_blend;
    base.translation += Vec3::new(
        bob_x + strike_wave * 0.04,
        bob_y - strike_wave * 0.14,
        strike_wave * 0.10,
    );
    base.rotation = base.rotation
        * Quat::from_rotation_x(-0.25 * strike_wave)
        * Quat::from_rotation_z(bob_roll - 0.55 * strike_wave)
        * Quat::from_rotation_y(-0.10 * strike_wave);

    *transform = base;
}

fn update_local_prediction(
    time: Res<Time>,
    scene: Res<SceneState>,
    input_state: Res<InputState>,
    mut prediction: ResMut<LocalPredictionState>,
) {
    const MOVE_SPEED: f32 = 6.0;
    const JUMP_SPEED: f32 = 7.5;
    const GRAVITY: f32 = 20.0;
    const COYOTE_TIME_SECONDS: f32 = 0.10;

    let Some(world) = scene.world_params else {
        return;
    };

    let Some(authoritative) = scene.latest_local_player.as_ref() else {
        return;
    };
    let authoritative_tick = scene.latest_snapshot.as_ref().map(|snapshot| snapshot.tick);

    if prediction.player.is_none() {
        prediction.player = Some(authoritative.clone());
        prediction.coyote_time_seconds = if authoritative.on_ground {
            COYOTE_TIME_SECONDS
        } else {
            0.0
        };
        prediction.last_server_tick = authoritative_tick;
    }

    let authoritative_changed = authoritative_tick != prediction.last_server_tick;
    let mut coyote_time_seconds = prediction.coyote_time_seconds;
    let player = prediction
        .player
        .as_mut()
        .expect("prediction should initialize from authoritative snapshot");

    if authoritative_changed {
        let position_error = authoritative.position - player.position;
        if position_error.length_squared() > 9.0 {
            *player = authoritative.clone();
            coyote_time_seconds = if player.on_ground {
                COYOTE_TIME_SECONDS
            } else {
                0.0
            };
        } else {
            let correction = 1.0 - (-20.0 * time.delta_secs()).exp();
            player.position = player.position.lerp(authoritative.position, correction * 0.35);
            player.velocity = player.velocity.lerp(authoritative.velocity, correction * 0.20);
            if authoritative.on_ground && player.position.y <= authoritative.position.y + 0.05 {
                player.on_ground = true;
            }
        }
    }

    let yaw = Quat::from_rotation_y(input_state.yaw);
    let world_direction = (yaw * Vec3::new(input_state.movement.x, 0.0, input_state.movement.z))
        .normalize_or_zero();
    player.velocity.x = world_direction.x * MOVE_SPEED;
    player.velocity.z = world_direction.z * MOVE_SPEED;

    if player.on_ground {
        coyote_time_seconds = COYOTE_TIME_SECONDS;
    } else {
        coyote_time_seconds = (coyote_time_seconds - time.delta_secs()).max(0.0);
    }

    if input_state.jump_buffer_seconds > 0.0 && (player.on_ground || coyote_time_seconds > 0.0) {
        player.velocity.y = JUMP_SPEED;
        player.on_ground = false;
        coyote_time_seconds = 0.0;
    } else if !player.on_ground {
        player.velocity.y -= GRAVITY * time.delta_secs();
    }

    player.position += player.velocity * time.delta_secs();

    let floor_height = world.ground_height as f32;
    if player.position.y <= floor_height + 1.5 {
        player.position.y = floor_height + 1.5;
        player.velocity.y = 0.0;
        player.on_ground = true;
        coyote_time_seconds = COYOTE_TIME_SECONDS;
    }

    let max_x = world.width_blocks as f32 - 1.0;
    let max_z = world.depth_blocks as f32 - 1.0;
    player.position.x = player.position.x.clamp(1.0, max_x);
    player.position.z = player.position.z.clamp(1.0, max_z);
    prediction.coyote_time_seconds = coyote_time_seconds;
    prediction.last_server_tick = authoritative_tick;
}

fn apply_fov_setting(
    menu_state: Res<MenuState>,
    mut projection: Single<&mut Projection, With<PlayerCamera>>,
) {
    if let Projection::Perspective(perspective) = &mut **projection {
        perspective.fov = menu_state.fov_degrees.to_radians();
    }
}

fn update_camera_from_state(
    prediction: Res<LocalPredictionState>,
    input_state: Res<InputState>,
    camera: Single<&mut Transform, With<PlayerCamera>>,
) {
    let mut transform = camera.into_inner();
    transform.rotation =
        Quat::from_rotation_y(input_state.yaw) * Quat::from_rotation_x(input_state.pitch);

    if let Some(player) = prediction.player.as_ref() {
        transform.translation = player.position + Vec3::Y * 0.6;
    }
}

fn base_viewmodel_transform() -> Transform {
    Transform {
        translation: Vec3::new(0.34, -0.18, -0.62),
        rotation: Quat::from_euler(EulerRot::XYZ, -0.40, -0.28, -0.22),
        ..default()
    }
}

fn build_viewmodel_arm_mesh() -> Mesh {
    let width = 0.18;
    let length = 0.68;
    let depth = 0.16;
    let skew = 0.12;

    let corners = [
        Vec3::new(0.0, 0.0, depth),
        Vec3::new(width, 0.0, depth),
        Vec3::new(width, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(skew, -length, depth),
        Vec3::new(width + skew, -length, depth),
        Vec3::new(width + skew, -length, 0.0),
        Vec3::new(skew, -length, 0.0),
    ];
    let faces = [
        ([0, 1, 2, 3], [0.0, 1.0, 0.0]),
        ([4, 7, 6, 5], [0.0, -1.0, 0.0]),
        ([0, 4, 5, 1], [0.0, 0.0, 1.0]),
        ([3, 2, 6, 7], [0.0, 0.0, -1.0]),
        ([0, 3, 7, 4], [-1.0, 0.0, 0.0]),
        ([1, 5, 6, 2], [1.0, 0.0, 0.0]),
    ];

    let mut positions = Vec::with_capacity(24);
    let mut normals = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);

    for (face_index, (face, normal)) in faces.into_iter().enumerate() {
        let base_index = (face_index * 4) as u32;
        for corner_index in face {
            let point = corners[corner_index];
            positions.push([point.x, point.y, point.z]);
            normals.push(normal);
        }
        indices.extend_from_slice(&[
            base_index,
            base_index + 1,
            base_index + 2,
            base_index,
            base_index + 2,
            base_index + 3,
        ]);
    }

    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

fn play_motion_audio(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    time: Res<Time>,
    scene: Res<SceneState>,
    mut audio_state: ResMut<AudioState>,
) {
    if !audio_state.handles_loaded {
        audio_state.step_handle = Some(asset_server.load("generated/sounds/step.wav"));
        audio_state.jump_handle = Some(asset_server.load("generated/sounds/jump.wav"));
        audio_state.land_handle = Some(asset_server.load("generated/sounds/land.wav"));
        audio_state.handles_loaded = true;
    }

    let Some(player) = scene.latest_local_player.as_ref() else {
        return;
    };

    audio_state.footstep_cooldown = (audio_state.footstep_cooldown - time.delta_secs()).max(0.0);
    let horizontal_speed = Vec2::new(player.velocity.x, player.velocity.z).length();
    let previous_grounded = audio_state.was_grounded.unwrap_or(player.on_ground);

    if previous_grounded && !player.on_ground && player.velocity.y > 0.5 {
        if let Some(handle) = &audio_state.jump_handle {
            commands.spawn((AudioPlayer::new(handle.clone()), PlaybackSettings::DESPAWN));
        }
    }

    if !previous_grounded && player.on_ground {
        if let Some(handle) = &audio_state.land_handle {
            commands.spawn((AudioPlayer::new(handle.clone()), PlaybackSettings::DESPAWN));
        }
    }

    if player.on_ground && horizontal_speed > 0.5 && audio_state.footstep_cooldown <= 0.0 {
        if let Some(handle) = &audio_state.step_handle {
            commands.spawn((AudioPlayer::new(handle.clone()), PlaybackSettings::DESPAWN));
            audio_state.footstep_cooldown = 0.4;
        }
    }

    audio_state.was_grounded = Some(player.on_ground);
}

fn update_debug_overlay(
    diagnostics: Res<DiagnosticsStore>,
    scene: Res<SceneState>,
    menu_state: Res<MenuState>,
    mut overlay: Single<&mut Text, With<DebugOverlay>>,
) {
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|fps| fps.smoothed())
        .unwrap_or(0.0);

    let mut text = format!(
        "fps: {:.0}\nmenu: {}\nClick to lock cursor, Esc to pause",
        fps,
        if menu_state.open { "open" } else { "closed" }
    );

    if let Some(snapshot) = scene.latest_snapshot.as_ref() {
        text = format!(
            "fps: {:.0}\ntick: {}\nplayers: {}\n{}",
            fps,
            snapshot.tick,
            snapshot.players.len(),
            text
        );
    }

    if let Some(player) = scene.latest_local_player.as_ref() {
        text = format!(
            "fps: {:.0}\npos: {:.2} {:.2} {:.2}\nvel: {:.2} {:.2} {:.2}\non_ground: {}\nfov: {:.0}\nClick to lock cursor, Esc to pause",
            fps,
            player.position.x,
            player.position.y,
            player.position.z,
            player.velocity.x,
            player.velocity.y,
            player.velocity.z,
            player.on_ground,
            menu_state.fov_degrees,
        );
    }

    **overlay = Text::new(text);
}
