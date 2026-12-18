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
    eggs::{relative_size, use_new_sheet, EggImages, PaintEggs},
    game::{
        new_round,
        playing::{BoardCorrectedEvent, EggsShuffledEvent, TilesPoppedEvent},
        pointers::{OtherPointers, Pointer},
        replay::BoardReplaced,
        session::Session,
        squaregg::{Position, COLS, ROWS},
        view::View,
        GameState, InternalGameState,
    },
    menu::settings::GameConfig,
    warm_up::WarmUp,
};

use super::{
    conversions::cell_center,
    hint::{Hint, Shake},
    input::Selection,
};

pub fn tiles_plugin(app: &mut App) {
    embedded_asset!(app, "tiles.wesl");
    app.add_plugins(Material2dPlugin::<TileMaterial>::default())
        .add_systems(OnEnter(GameState::Playing), spawn_tiles)
        .add_systems(OnEnter(GameState::Starting), drop_tiles.after(new_round))
        .add_systems(Update, warm_up.run_if(resource_added::<EggImages>))
        .add_systems(
            Update,
            update_tiles
                .after(super::hint::give_hints)
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            Update,
            use_new_sheet::<TileMaterial>
                .run_if(resource_exists_and_changed::<EggImages>)
                .before(PaintEggs),
        )
        .add_observer(let_tiles_fly)
        .add_observer(let_tiles_slide)
        .add_observer(correct_tiles)
        .add_observer(replace_tiles);
}

const ATTRIBUTE_MIDDLE: MeshVertexAttribute =
    MeshVertexAttribute::new("Tile_Middle", 5_318_008_001, VertexFormat::Float32x2);
const ATTRIBUTE_FLIGHT: MeshVertexAttribute =
    MeshVertexAttribute::new("Tile_Flight", 5_318_008_002, VertexFormat::Float32x3);

/// The egg art is square with the egg filling its height, so this is the egg's height.
const EGG_SIZE: f32 = 44.;
const FASTEST: f32 = 1200.;
/// The flight of an egg that is still on the board.
const RESTING: [f32; 3] = [0., 0., -1.];
/// Minus when an egg lands in its place, minus this, is its flight.
const FALLING: f32 = 10_000.;
/// The first egg lands this long after the countdown begins, which is longer than any egg falls from
/// above the screen in `tiles.wesl`. The last one lands this much later at most, and then it bounces.
const FIRST_LANDING: f32 = 0.8;
const WAVE: f32 = 1.4;
const BOUNCE: f32 = 0.18;
/// They are all in their places this long before the round starts.
const IN_PLACE: f32 = 0.4;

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
    shake: Shake,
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

/// Of the two triangles that a tile consists of.
fn corner_indices(first: usize) -> [u32; 6] {
    [0, 1, 2, 2, 1, 3].map(|corner| (first + corner) as u32)
}

/// The place of each corner, from the middle of the egg, and where that is in the egg art.
fn corners_of(number: i32, eggs: &EggImages) -> [([f32; 3], [f32; 2]); 4] {
    let uv = eggs.uv(number);
    let half = EGG_SIZE * relative_size(number) / 2.;
    [(-1., 1.), (-1., -1.), (1., 1.), (1., -1.)].map(|(x, y)| {
        let corner = [x * half, y * half, 0.];
        let u = if x < 0. { uv.min.x } else { uv.max.x };
        let v = if y > 0. { uv.min.y } else { uv.max.y };
        (corner, [u, v])
    })
}

fn tiles_mesh(board: &[Vec<Option<i32>>], config: &GameConfig, eggs: &EggImages) -> Mesh {
    let mut corners = Vec::new();
    let mut uvs = Vec::new();
    let mut middles = Vec::new();
    let mut indices = Vec::new();

    for row in 0..ROWS as usize {
        for col in 0..COLS as usize {
            let middle = cell_center(col as i32, row as i32, config);
            let number = board[row][col];
            if number.is_some() {
                indices.extend(corner_indices(first_corner(row, col)));
            }

            for (corner, uv) in corners_of(number.unwrap_or(1), eggs) {
                corners.push(corner);
                uvs.push(uv);
                middles.push(middle.to_array());
            }
        }
    }

    let flights = vec![RESTING; corners.len()];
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
    hint: Res<Hint>,
    view: Res<View>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TileMaterial>>,
) {
    let mesh = meshes.add(tiles_mesh(&internal_game_state.0.board, &config, &eggs));
    let material = |raised| tile_material(raised, &hint, &eggs, &view);
    spawn_both(
        &mut commands,
        mesh,
        material,
        &mut materials,
        GameState::Playing,
    );
}

/// The eggs that rest are behind the ones that move.
fn spawn_both(
    commands: &mut Commands,
    mesh: Handle<Mesh>,
    material: impl Fn(bool) -> TileMaterial,
    materials: &mut Assets<TileMaterial>,
    until: GameState,
) {
    for (raised, z) in [(false, RESTING_Z), (true, RAISED_Z)] {
        let material = materials.add(material(raised));
        commands.spawn((
            Tiles { raised },
            DespawnOnExit(until),
            drawn(mesh.clone(), material),
            Transform::from_xyz(0., 0., z),
        ));
    }
}

/// During the countdown the eggs fall into their places from above the screen, and they land in a wave
/// from the top left. When the round starts, the ones of [spawn_tiles] are in the same places.
fn drop_tiles(
    mut commands: Commands,
    internal_game_state: Res<InternalGameState>,
    session: Res<Session>,
    time: Res<Time>,
    config: Res<GameConfig>,
    eggs: Res<EggImages>,
    hint: Res<Hint>,
    view: Res<View>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TileMaterial>>,
) {
    // also when someone comes during the countdown of the others
    let countdown = session.round.starts_in_ms as f32 / 1000.;
    let wave = WAVE.min(countdown - FIRST_LANDING - BOUNCE - IN_PLACE);
    if wave < 0. {
        return;
    }
    let mut mesh = tiles_mesh(&internal_game_state.0.board, &config, &eggs);
    let Some(VertexAttributeValues::Float32x3(flights)) = mesh.attribute_mut(ATTRIBUTE_FLIGHT)
    else {
        return;
    };
    let now = time.elapsed_secs_wrapped() + FIRST_LANDING;
    let wraps = time.wrap_period().as_secs_f32();
    // the board is turned on a phone held upright, and the wave goes over the screen
    let on_screen =
        |col: usize, row: usize| view.to_screen(cell_center(col as i32, row as i32, &config));
    let corner = on_screen(COLS as usize - 1, ROWS as usize - 1).abs();
    for row in 0..ROWS as usize {
        for col in 0..COLS as usize {
            let landing = (now + wave * wave_delay(on_screen(col, row), corner)) % wraps;
            let first = first_corner(row, col);
            flights[first..first + 4].fill([0., 0., -FALLING - landing]);
        }
    }
    let material = |raised| tile_material(raised, &hint, &eggs, &view);
    let mesh = meshes.add(mesh);
    spawn_both(
        &mut commands,
        mesh,
        material,
        &mut materials,
        GameState::Starting,
    );
}

/// From 0 for the egg in the top left corner of the screen to 1 for the one in the bottom right, and the
/// same for all eggs on a line at 45 degrees. The wave begins slowly and gets faster and faster. The
/// middle of the board is at 0, with a corner here.
fn wave_delay(at: Vec2, corner: Vec2) -> f32 {
    let size = corner.x + corner.y;
    if size <= 0. {
        return 0.;
    }
    let along = ((at.x - at.y + size) / (2. * size)).clamp(0., 1.);
    // how far it has come goes with the square of the time
    along.sqrt()
}

fn tile_material(raised: bool, hint: &Hint, eggs: &EggImages, view: &View) -> TileMaterial {
    TileMaterial {
        uniform: TilesUniform {
            selections: [NO_SELECTION; SELECTIONS],
            upright: view.to_world(Vec2::X),
            raised: raised as u32,
            padding: 0,
            shake: hint.shake.clone(),
        },
        sheet: eggs.sheet(),
    }
}

fn drawn(mesh: Handle<Mesh>, material: Handle<TileMaterial>) -> impl Bundle {
    (
        Mesh2d(mesh),
        MeshMaterial2d(material),
        // the shader puts the eggs in their places, and Bevy doesn't know about that
        NoFrustumCulling,
    )
}

fn warm_up(
    mut commands: Commands,
    internal_game_state: Res<InternalGameState>,
    config: Res<GameConfig>,
    eggs: Res<EggImages>,
    hint: Res<Hint>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TileMaterial>>,
) {
    let mesh = meshes.add(tiles_mesh(&internal_game_state.0.board, &config, &eggs));
    // none of the eggs is raised, so this one shows nothing
    let material = materials.add(tile_material(true, &hint, &eggs, &View::default()));
    commands.spawn((WarmUp, drawn(mesh, material)));
}

fn update_tiles(
    selection: Res<Selection>,
    others: Res<OtherPointers>,
    view: Res<View>,
    hint: Res<Hint>,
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
            shake: hint.shake.clone(),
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

    fly(flights, &popped.tiles, time.elapsed_secs_wrapped());
}

fn let_tiles_slide(
    shuffled: On<EggsShuffledEvent>,
    time: Res<Time>,
    config: Res<GameConfig>,
    tiles: Query<&Mesh2d, With<Tiles>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    // both of them have the same mesh
    if let Some(mut mesh) = tiles.iter().next().and_then(|mesh| meshes.get_mut(&mesh.0)) {
        let now = time.elapsed_secs_wrapped();
        slide(&mut mesh, &shuffled.moves, now, &config);
    }
}

/// The eggs go from one place to another. They look the same there.
fn slide(mesh: &mut Mesh, moves: &[(Position, Position)], now: f32, config: &GameConfig) {
    let firsts = moves.iter().map(|(from, to)| {
        let [from, to] = [from, to].map(|at| first_corner(at.row, at.col));
        (from, to)
    });
    let firsts: Vec<_> = firsts.collect();
    if let Some(VertexAttributeValues::Float32x3(corners)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        let before = corners.clone();
        for (from, _) in &firsts {
            // nothing is drawn where all of the corners are in the same place
            corners[*from..from + 4].fill([0.; 3]);
        }
        for (from, to) in &firsts {
            corners[*to..to + 4].copy_from_slice(&before[*from..from + 4]);
        }
    }
    if let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
        let before = uvs.clone();
        for (from, to) in &firsts {
            uvs[*to..to + 4].copy_from_slice(&before[*from..from + 4]);
        }
    }
    if let Some(VertexAttributeValues::Float32x3(flights)) = mesh.attribute_mut(ATTRIBUTE_FLIGHT) {
        for ((from, to), (_, first)) in moves.iter().zip(&firsts) {
            let [from, to] = [from, to].map(|at| cell_center(at.col as i32, at.row as i32, config));
            let way = from - to;
            flights[*first..first + 4].fill([way.x, way.y, -2. - now]);
        }
    }
    if let Some(Indices::U32(indices)) = mesh.indices_mut() {
        for (_, to) in &firsts {
            if !indices.contains(&(*to as u32)) {
                indices.extend(corner_indices(*to));
            }
        }
    }
}

fn fly(flights: &mut [[f32; 3]], tiles: &[Position], now: f32) {
    for tile in tiles {
        let velocity = Vec2::new(rand::random::<f32>() - 0.5, rand::random()) * FASTEST;
        let first = first_corner(tile.row, tile.col);
        if let Some(corners) = flights.get_mut(first..first + 4) {
            corners.fill([velocity.x, velocity.y, now]);
        }
    }
}

fn correct_tiles(
    corrected: On<BoardCorrectedEvent>,
    time: Res<Time>,
    eggs: Res<EggImages>,
    tiles: Query<&Mesh2d, With<Tiles>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(mut mesh) = tiles.iter().next().and_then(|mesh| meshes.get_mut(&mesh.0)) else {
        return;
    };

    if let Some(VertexAttributeValues::Float32x3(flights)) = mesh.attribute_mut(ATTRIBUTE_FLIGHT) {
        fly(flights, &corrected.popped, time.elapsed_secs_wrapped());
        for (tile, _) in &corrected.restored {
            let first = first_corner(tile.row, tile.col);
            flights[first..first + 4].fill(RESTING);
        }
    }

    // Eggs that were already gone when the player joined aren't in the mesh yet.
    for (tile, number) in &corrected.restored {
        let first = first_corner(tile.row, tile.col);
        for (index, (corner, uv)) in corners_of(*number, &eggs).into_iter().enumerate() {
            if let Some(VertexAttributeValues::Float32x3(corners)) =
                mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
            {
                corners[first + index] = corner;
            }
            if let Some(VertexAttributeValues::Float32x2(uvs)) =
                mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0)
            {
                uvs[first + index] = uv;
            }
        }
        if let Some(Indices::U32(indices)) = mesh.indices_mut() {
            if !indices.contains(&(first as u32)) {
                indices.extend(corner_indices(first));
            }
        }
    }
}
