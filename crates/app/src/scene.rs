// SPDX-License-Identifier: GPL-3.0-or-later
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;

#[derive(Component)]
struct Hull;

pub fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(Color::srgb(0.45, 0.75, 0.9)))
        .add_systems(Startup, launch)
        .add_systems(Update, bob);
}

fn launch(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        Msaa::Sample4,
        Tonemapping::None,
        Transform::from_xyz(0.0, 3.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight { illuminance: 8_000.0, ..default() },
        Transform::from_xyz(3.0, 6.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(40.0, 40.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.05, 0.3, 0.5))),
    ));
    commands.spawn((
        Hull,
        Mesh3d(meshes.add(Cuboid::new(1.0, 0.5, 2.2))),
        MeshMaterial3d(materials.add(Color::srgb(0.85, 0.25, 0.15))),
    ));
    commands.spawn((
        Text::new("helsinking"),
        TextFont::from_font_size(40.0),
        Node { position_type: PositionType::Absolute, left: px(24), top: px(16), ..default() },
    ));
}

fn bob(time: Res<Time>, mut hulls: Query<&mut Transform, With<Hull>>) {
    let t = time.elapsed_secs();
    for mut hull in &mut hulls {
        hull.translation.y = 0.25 + 0.15 * (t * 1.7).sin();
        hull.rotation = Quat::from_euler(EulerRot::YXZ, t * 0.4, 0.08 * t.sin(), 0.1 * (t * 1.3).cos());
    }
}
