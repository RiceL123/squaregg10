//! The eggs behind the menus: a tilted, repeating pattern with a wave running through it, in
//! which every now and then an egg bounces. The movement is in `background.wesl`.

use bevy::{
    asset::{embedded_asset, embedded_path, AssetPath, RenderAssetUsages},
    camera::visibility::NoFrustumCulling,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dPlugin},
    window::PrimaryWindow,
};
use rand::RngExt;

use crate::{
    appearance::Appearance,
    eggs::{relative_size, use_new_sheet, EggImages, PaintEggs, NUMBERS},
    SystemState,
};

pub fn background_plugin(app: &mut App) {
    embedded_asset!(app, "background.wesl");
    app.add_plugins(Material2dPlugin::<EggMaterial>::default())
        .add_systems(
            Update,
            (
                spawn_pattern.run_if(resource_added::<EggImages>),
                fit_to_window.run_if(in_state(SystemState::Menu)),
                show_in_menus,
            )
                .chain(),
        )
        .add_systems(
            Update,
            use_new_sheet::<EggMaterial>
                .run_if(resource_exists_and_changed::<EggImages>)
                .before(PaintEggs),
        );
}

/// They would be too distracting while playing.
fn show_in_menus(
    appearance: Res<Appearance>,
    system_state: Res<State<SystemState>>,
    mut pattern: Single<&mut Visibility, With<Pattern>>,
) {
    let in_menu = *system_state.get() == SystemState::Menu;
    pattern.set_if_neq(match in_menu && appearance.background {
        true => Visibility::Inherited,
        false => Visibility::Hidden,
    });
}

/// All of the eggs. Tilting this tilts the direction of the wave with them.
#[derive(Component)]
struct Pattern;

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct EggMaterial {
    #[texture(0)]
    #[sampler(1)]
    sheet: Handle<Image>,
}

fn shader() -> ShaderRef {
    AssetPath::from_path_buf(embedded_path!("background.wesl"))
        .with_source("embedded")
        .into()
}

impl Material2d for EggMaterial {
    fn vertex_shader() -> ShaderRef {
        shader()
    }

    fn fragment_shader() -> ShaderRef {
        shader()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }
}

/// Goes behind text that would be hard to read on top of the eggs.
pub const PANEL_COLOR: Color = Color::srgba(0.1, 0.1, 0.11, 0.92);

/// Eggs per side. The pattern grows with the window, so there are never more than this.
const SIDE: i32 = 24;
const SPACING: f32 = 66.;
const EGG_SIZE: f32 = 60.;
const TILT_DEGREES: f32 = -30.;

const Z: f32 = -100.;

fn spawn_pattern(
    mut commands: Commands,
    eggs: Res<EggImages>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<EggMaterial>>,
) {
    let mut rng = rand::rng();
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    let mut rests_and_seeds = Vec::new();
    let mut indices = Vec::new();

    // From the top down, as the eggs are drawn in this order and bounce over the ones above them.
    for row in (0..SIDE).rev() {
        for col in 0..SIDE {
            // every row continues the count a few numbers further on
            let number = (col + row * 4) % NUMBERS + 1;
            let middle = (SIDE - 1) as f32 / 2.;
            let shift = if row % 2 == 0 { -0.25 } else { 0.25 };
            let rest = Vec2::new(col as f32 - middle + shift, row as f32 - middle) * SPACING;
            let seed = rng.random_range(0f32..1.);

            let first = positions.len() as u32;
            indices.extend([0, 1, 2, 2, 1, 3].map(|corner| first + corner));
            let uv = eggs.uv(number);
            let half = EGG_SIZE * relative_size(number) / 2.;
            for (x, y) in [(-1., 1.), (-1., -1.), (1., 1.), (1., -1.)] {
                positions.push([x * half, y * half, 0.]);
                uvs.push([
                    if x < 0. { uv.min.x } else { uv.max.x },
                    if y > 0. { uv.min.y } else { uv.max.y },
                ]);
                // not a colour: it's what there is room for this in
                rests_and_seeds.push([rest.x, rest.y, seed, 0.]);
            }
        }
    }

    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, rests_and_seeds)
    .with_inserted_indices(Indices::U32(indices));

    commands.spawn((
        Pattern,
        Mesh2d(meshes.add(mesh)),
        MeshMaterial2d(materials.add(EggMaterial {
            sheet: eggs.sheet(),
        })),
        // without the shader all of the eggs would be in the same place, and that's what Bevy sees
        NoFrustumCulling,
    ));
}

fn fit_to_window(
    window: Single<&Window, With<PrimaryWindow>>,
    mut pattern: Single<&mut Transform, With<Pattern>>,
) {
    // However it is tilted, a square as wide as the window's diagonal covers the window. The outer
    // eggs don't count, as the wave moves them.
    let covered = (SIDE - 2) as f32 * SPACING;
    let scale = window.size().length() / covered;

    pattern.set_if_neq(
        Transform::from_xyz(0., 0., Z)
            .with_rotation(Quat::from_rotation_z(TILT_DEGREES.to_radians()))
            .with_scale(Vec3::new(scale, scale, 1.)),
    );
}
