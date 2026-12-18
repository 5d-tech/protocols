//! {{TITLE}}: the game world, built for the web (WebGL2) and shown by the
//! agent as a scene. The page (web/) owns the protocol and the agent; this
//! crate owns the world. Replace the pillars with the real game.

mod bridge;

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::view::DebandDither;

use bridge::Inbox;

const SKY: Color = Color::srgb(0.62, 0.8, 0.95);
/// The sky while the agent thinks: a shift you feel without reading anything.
const THINKING_SKY: Color = Color::srgb(0.96, 0.72, 0.62);

/// Whether the agent is working on the person's last input.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    #[default]
    Clear,
    Thinking,
}

/// One pillar per option the agent offers.
#[derive(Component)]
struct Pillar {
    index: usize,
}

#[derive(Resource)]
struct Look {
    mesh: Handle<Mesh>,
    idle: Handle<StandardMaterial>,
    picked: Handle<StandardMaterial>,
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "{{TITLE}}".into(),
                canvas: Some("#bevy".into()),
                fit_canvas_to_parent: true,
                // Let the page keep its own keys (browser shortcuts, HUD buttons).
                prevent_default_event_handling: false,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(SKY))
        .init_resource::<Mode>()
        .init_resource::<Inbox>()
        .add_systems(Startup, setup)
        .add_systems(Update, (bridge::receive, apply_inbox, spin, tint_sky).chain())
        .run();
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    // Meshes are built in code: .glb is not a scene file type, and gltf
    // support costs bytes.
    commands.insert_resource(Look {
        mesh: meshes.add(Cuboid::new(0.8, 2.0, 0.8)),
        idle: materials.add(StandardMaterial { base_color: Color::srgb(0.95, 0.95, 0.97), ..default() }),
        picked: materials.add(StandardMaterial { base_color: Color::srgb(1.0, 0.49, 0.47), ..default() }),
    });
    commands.insert_resource(GlobalAmbientLight { brightness: 400.0, ..default() });
    commands.spawn((
        DirectionalLight { illuminance: 9_000.0, ..default() },
        Transform::from_xyz(-3.0, 10.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // Tonemapping LUTs need the ktx2/zstd features; skip them to save bytes.
    // Without tonemapping, dithering does nothing.
    commands.spawn((
        Camera3d::default(),
        Tonemapping::None,
        DebandDither::Disabled,
        Transform::from_xyz(0.0, 3.0, 9.0).looking_at(Vec3::new(0.0, 0.5, 0.0), Vec3::Y),
    ));
    bridge::send_event(r#"{"type":"ready"}"#);
}

/// Applies the page's commands.
fn apply_inbox(
    mut commands: Commands,
    mut inbox: ResMut<Inbox>,
    mut mode: ResMut<Mode>,
    look: Res<Look>,
    pillars: Query<(Entity, &Pillar)>,
    mut materials: Query<(&Pillar, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    if let Some(n) = inbox.options.take() {
        for (entity, _) in &pillars {
            commands.entity(entity).despawn();
        }
        for index in 0..n {
            let x = (index as f32 - (n as f32 - 1.0) / 2.0) * 1.6;
            commands.spawn((
                Pillar { index },
                Mesh3d(look.mesh.clone()),
                MeshMaterial3d(look.idle.clone()),
                Transform::from_xyz(x, 1.0, 0.0),
            ));
        }
    }
    if let Some(pick) = inbox.pick.take() {
        for (pillar, mut material) in &mut materials {
            material.0 = if Some(pillar.index) == pick { look.picked.clone() } else { look.idle.clone() };
        }
    }
    if let Some(next) = inbox.mode.take() {
        *mode = next;
    }
}

/// Pillars turn slowly, faster while the agent thinks: the world is never
/// frozen during a model turn.
fn spin(time: Res<Time>, mode: Res<Mode>, mut pillars: Query<&mut Transform, With<Pillar>>) {
    let speed = if *mode == Mode::Thinking { 2.5 } else { 0.4 };
    for mut transform in &mut pillars {
        transform.rotate_y(speed * time.delta_secs());
    }
}

fn tint_sky(mode: Res<Mode>, mut clear: ResMut<ClearColor>) {
    if mode.is_changed() {
        clear.0 = if *mode == Mode::Thinking { THINKING_SKY } else { SKY };
    }
}
