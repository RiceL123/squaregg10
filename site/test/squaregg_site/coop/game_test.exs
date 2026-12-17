defmodule SquareggSite.Coop.GameTest do
  use ExUnit.Case, async: true

  alias SquareggSite.Coop.Game

  defp with_bottom_row(numbers) do
    game = Game.new(0)
    row = for {number, col} <- Enum.with_index(numbers), into: %{}, do: {{0, col}, number}
    %{game | board: Map.merge(game.board, row)}
  end

  defp cols(left, right), do: %{left: left, right: right, lower: 0, upper: 0}

  # The Rust tests have the same boards.
  test "a map always has the same board" do
    for {map, bottom, top} <- [
          {0, [4, 8, 7, 5, 7, 9, 5, 6, 9, 5, 2, 5, 6, 5, 7, 9, 6, 7],
           [2, 8, 1, 4, 7, 4, 9, 1, 1, 4, 1, 8, 5, 2, 2, 4, 9, 1]},
          {123_456, [8, 6, 6, 3, 6, 7, 9, 2, 6, 4, 4, 6, 7, 2, 2, 3, 2, 3],
           [8, 7, 8, 5, 7, 8, 5, 5, 5, 1, 9, 8, 2, 6, 5, 2, 1, 4]},
          {999_999, [6, 1, 7, 5, 2, 5, 3, 9, 8, 3, 9, 9, 1, 3, 3, 7, 3, 4],
           [9, 8, 7, 7, 2, 5, 4, 4, 7, 2, 3, 9, 6, 4, 6, 9, 8, 7]}
        ] do
      game = Game.new(map)
      rows = Game.rows(game)

      assert game.map == map
      assert Enum.map(rows, &length/1) == List.duplicate(18, 11)
      assert {hd(rows), List.last(rows)} == {bottom, top}
    end
  end

  test "anything that isn't a map gives a random one" do
    for no_map <- [nil, -1, 1_000_000, 5.0, "5", [], %{}] do
      game = Game.new(no_map)

      assert game.map in 0..999_999
      assert game == Game.new(game.map)
    end

    assert Game.new(nil).map != Game.new(nil).map
  end

  test "popping scores the tiles and their area" do
    {:ok, {game, popped}} = Game.pop(with_bottom_row([3, 7]), cols(0, 1))

    assert popped == %{
             tiles: [[0, 0], [0, 1]],
             area: cols(0, 1),
             area_points: 2,
             combo: 0,
             combo_points: 0,
             score: 2 + 2
           }

    assert game.score == 4
    assert [[nil, nil, third | _] | _] = Game.rows(game)
    assert third in 1..9
  end

  test "touching the previous area is a combo" do
    {:ok, {game, _}} = Game.pop(with_bottom_row([4, 3, 7, 6]), cols(1, 2))
    {:ok, {game, popped}} = Game.pop(game, cols(0, 3))

    assert %{tiles: [[0, 0], [0, 3]], area_points: 4, combo: 1, combo_points: 2} = popped
    assert game.score == 2 + 2 + (2 + 4 + 2)
  end

  test "an area next to the previous one ends the combo" do
    {:ok, {game, _}} = Game.pop(with_bottom_row([4, 3, 7, 6, 5, 5]), cols(1, 2))
    {:ok, {game, _}} = Game.pop(game, cols(0, 3))

    assert {:ok, {_, %{combo: 0, combo_points: 0}}} = Game.pop(game, cols(4, 5))
  end

  test "combo points are twice the combo" do
    points =
      for combo <- 0..6 do
        game = %{with_bottom_row([3, 7]) | combo: combo, prev_area: cols(0, 1)}
        {:ok, {_, popped}} = Game.pop(game, cols(0, 1))
        popped.combo_points
      end

    assert points == [2, 4, 6, 8, 10, 12, 14]
  end

  test "the area only spans the popped tiles, not the whole selection" do
    game = %{Game.new(0) | board: %{{2, 3} => 4, {4, 5} => 6}}
    {:ok, {_, popped}} = Game.pop(game, %{left: 0, right: 17, lower: 0, upper: 10})

    assert popped.tiles == [[2, 3], [4, 5]]
    assert popped.area == %{left: 3, right: 5, lower: 2, upper: 4}
    assert popped.area_points == 9
  end

  test "the tiles can shuffle when nothing adds up any more, and the score and last area stay" do
    stuck = %{{4, 0} => 5, {4, 1} => 9, {4, 2} => 5}
    game = %{Game.new(0) | board: Map.merge(stuck, %{{0, 0} => 3, {0, 1} => 7})}
    assert Game.shuffle(game) == :error

    {:ok, {game, _}} = Game.pop(game, cols(0, 1))
    assert game.board == stuck
    {:ok, {game, moves}} = Game.shuffle(game)

    assert moves != []
    assert {game.score, game.prev_area} == {4, cols(0, 1)}
    assert game.board |> Map.values() |> Enum.sort() == [5, 5, 9]

    moved = for [from, to] <- moves, into: %{}, do: {to, from}

    for {{row, col}, number} <- game.board do
      [from_row, from_col] = Map.get(moved, [row, col], [row, col])
      assert stuck[{from_row, from_col}] == number
    end

    # there is something to pop again
    assert Game.shuffle(game) == :error
  end

  test "five 9s stay where they are" do
    nines = for col <- 0..4, into: %{}, do: {{4, col}, 9}
    assert Game.shuffle(%{Game.new(0) | board: nines}) == :error
  end

  test "other sums and popped tiles can't be popped" do
    game = with_bottom_row([3, 7, 1])

    assert Game.pop(game, cols(0, 2)) == :error
    {:ok, {game, _}} = Game.pop(game, cols(0, 1))
    assert Game.pop(game, cols(0, 1)) == :error
  end

  test "areas that aren't on the board can't be popped" do
    game = %{Game.new(0) | board: %{{10, 17} => 10}}
    corner = %{left: 17, right: 17, lower: 10, upper: 10}

    for area <- [
          %{corner | left: -1},
          %{corner | right: 18},
          %{corner | lower: -1},
          %{corner | upper: 11},
          %{corner | left: 17, right: 16}
        ] do
      assert Game.pop(game, area) == :error
    end

    assert {:ok, _} = Game.pop(game, corner)
  end
end
