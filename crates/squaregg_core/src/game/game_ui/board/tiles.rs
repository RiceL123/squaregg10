//! Draws the eggs. `tiles.wesl` has the details.

use bevy::{
    asset::{embedded_asset, embedded_path, AssetPath},
    camera::visibility::NoFrustumCulling,
    mesh::{
        Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology,
        VertexAttributeValues,
    },
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        VertexFormat,
    },
    shader::ShaderRef,
    sprite_render::{AlphaMode2d, Material2d, Material2dKey, Material2dPipeline, Material2dPlugin},
};

use crate::{
    eggs::{relative_size, EggImages},
    game::{
        playing::TilesPoppedEvent,
        pointers::{OtherPointers, Pointer},
        replay::BoardReplaced,
        squaregg::{COLS, ROWS},
        view::View,
        GameState, InternalGameState,
    },
    menu::settings::GameConfig,
};

use super::{conversions::cell_center, input::Selection, OnBoard};

pub fn tiles_plugin(app: &mut App) {
    embedded_asset!(app, "tiles.wesl");
    app.add_plugins(Material2dPlugin::<TileMaterial>::default())
        .add_systems(OnEnter(GameState::Playing), spawn_tiles)
        .add_systems(
            Update,
            update_tiles
                .after(super::input::SelectionSystems)
                .run_if(in_state(GameState::Playing)),
        )
        .add_observer(let_tiles_fly)
        .add_observer(replace_tiles);
}

const ATTRIBUTE_MIDDLE: MeshVertexAttribute =
    MeshVertexAttribute::new("Tile_Middle", 5_318_008_001, VertexFormat::Float32x2);
const ATTRIBUTE_FLIGHT: MeshVertexAttribute =
    MeshVertexAttribute::new("Tile_Flight", 5_318_008_002, VertexFormat::Float32x3);

/// The egg art is square with the egg filling its height, so this is the egg's height.
const EGG_SIZE: f32 = 44.;
const FASTEST: f32 = 1200.;

const RESTING_Z: f32 = 0.;
/// In front of everything else that is on the board.
const RAISED_Z: f32 = 100.;

/// The player's own selection, and those of eight others.
const SELECTIONS: usize = 9;
/// Doesn't contain anything.
const NO_SELECTION: Vec4 = Vec4::new(1., 1., -1., -1.);

#[derive(Component)]
struct Tiles {
    raised: bool,
}

#[derive(ShaderType, Clone, PartialEq)]
struct TilesUniform {
    selections: [Vec4; SELECTIONS],
    upright: Vec2,
    raised: u32,
    padding: u32,
}

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct TileMaterial {
    #[uniform(0)]
    uniform: TilesUniform,
    #[texture(1)]
    #[sampler(2)]
    sheet: Handle<Image>,
}

fn shader() -> ShaderRef {
    AssetPath::from_path_buf(embedded_path!("tiles.wesl"))
        .with_source("embedded")
        .into()
}

impl Material2d for TileMaterial {
    fn vertex_shader() -> ShaderRef {
        shader()
    }

    fn fragment_shader() -> ShaderRef {
        shader()
    }

    fn alpha_mode(&self) -> AlphaMode2d {
        AlphaMode2d::Blend
    }

    fn specialize(
        _pipeline: &Material2dPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        _key: Material2dKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
            ATTRIBUTE_MIDDLE.at_shader_location(2),
            ATTRIBUTE_FLIGHT.at_shader_location(3),
        ])?];
        Ok(())
    }
}

/// Every cell has its four corners in the mesh, also the empty ones, so they are easy to find.
fn first_corner(row: usize, col: usize) -> usize {
    (row * COLS as usize + col) * 4
}

fn tiles_mesh(board: &[Vec<Option<i32>>], config: &GameConfig, eggs: &EggImages) -> Mesh {
    let mut corners = Vec::new();
    let mut uvs = Vec::new();
    let mut middles = Vec::new();
    let mut indices = Vec::new();

    for row in 0..ROWS as usize {
        for col in 0..COLS as usize {
            let first = first_corner(row, col) as u32;
            let middle = cell_center(col as i32, row as i32, config);
            let number = board[row][col];
            if number.is_some() {
                indices.extend([0, 1, 2, 2, 1, 3].map(|corner| first + corner));
            }

            let number = number.unwrap_or(1);
            let uv = eggs.uv(number);
            let half = EGG_SIZE * relative_size(number) / 2.;
            for (x, y) in [(-1., 1.), (-1., -1.), (1., 1.), (1., -1.)] {
                corners.push([x * half, y * half, 0.]);
                uvs.push([
                    if x < 0. { uv.min.x } else { uv.max.x },
                    if y > 0. { uv.min.y } else { uv.max.y },
                ]);
                middles.push(middle.to_array());
            }
        }
    }

    let flights = vec![[0., 0., -1.]; corners.len()];
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(ATTRIBUTE_MIDDLE, middles)
        .with_inserted_attribute(ATTRIBUTE_FLIGHT, flights)
        .with_inserted_indices(Indices::U32(indices))
}

fn spawn_tiles(
    mut commands: Commands,
    internal_game_state: Res<InternalGameState>,
    config: Res<GameConfig>,
    eggs: Res<EggImages>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TileMaterial>>,
) {
    let mesh = meshes.add(tiles_mesh(&internal_game_state.0.board, &config, &eggs));

    for (raised, z) in [(false, RESTING_Z), (true, RAISED_Z)] {
        commands.spawn((
            Tiles { raised },
            OnBoard,
            Mesh2d(mesh.clone()),
            MeshMaterial2d(materials.add(TileMaterial {
                uniform: TilesUniform {
                    selections: [NO_SELECTION; SELECTIONS],
                    upright: Vec2::X,
                    raised: raised as u32,
                    padding: 0,
                },
                sheet: eggs.sheet(),
            })),
            Transform::from_xyz(0., 0., z),
            // the shader puts the eggs in their places, and Bevy doesn't know about that
            NoFrustumCulling,
        ));
    }
}

fn update_tiles(
    selection: Res<Selection>,
    others: Res<OtherPointers>,
    view: Res<View>,
    tiles: Query<(&Tiles, &MeshMaterial2d<TileMaterial>)>,
    mut materials: ResMut<Assets<TileMaterial>>,
) {
    let mut selections = [NO_SELECTION; SELECTIONS];
    let others = others.0.values().filter_map(Pointer::rect);
    for (slot, area) in selections
        .iter_mut()
        .zip(selection.area.into_iter().chain(others))
    {
        *slot = Vec4::new(area.min.x, area.min.y, area.max.x, area.max.y);
    }
    let upright = view.to_world(Vec2::X);

    for (tiles, material) in &tiles {
        let uniform = TilesUniform {
            selections,
            upright,
            raised: tiles.raised as u32,
            padding: 0,
        };
        // only what is different is sent to the GPU
        if materials
            .get(material)
            .is_some_and(|m| m.uniform != uniform)
        {
            if let Some(mut material) = materials.get_mut(material) {
                material.uniform = uniform;
            }
        }
    }
}

fn replace_tiles(
    _: On<BoardReplaced>,
    internal_game_state: Res<InternalGameState>,
    config: Res<GameConfig>,
    eggs: Res<EggImages>,
    tiles: Query<&Mesh2d, With<Tiles>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // both of them have the same mesh
    if let Some(mut mesh) = tiles.iter().next().and_then(|mesh| meshes.get_mut(&mesh.0)) {
        *mesh = tiles_mesh(&internal_game_state.0.board, &config, &eggs);
    }
}

fn let_tiles_fly(
    popped: On<TilesPoppedEvent>,
    time: Res<Time>,
    tiles: Query<&Mesh2d, With<Tiles>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // both of them have the same mesh
    let Some(mut mesh) = tiles.iter().next().and_then(|mesh| meshes.get_mut(&mesh.0)) else {
        return;
    };
    let Some(VertexAttributeValues::Float32x3(flights)) = mesh.attribute_mut(ATTRIBUTE_FLIGHT)
    else {
        return;
    };

    let now = time.elapsed_secs_wrapped();
    for tile in &popped.tiles {
        let velocity = Vec2::new(rand::random::<f32>() - 0.5, rand::random()) * FASTEST;
        let first = first_corner(tile.row, tile.col);
        if let Some(corners) = flights.get_mut(first..first + 4) {
            corners.fill([velocity.x, velocity.y, now]);
        }
    }
}
