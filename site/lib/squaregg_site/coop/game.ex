defmodule SquareggSite.Coop.Game do
  @moduledoc """
  The board and score of a co-op round.

  These are the same rules as in `crates/squaregg_core/src/game/squaregg.rs`, so change both together.
  That includes the boards: the number of a map gives the same board in both.
  Row 0 is the bottom row.
  """

  import Bitwise

  alias SquareggSite.Coop.Game

  @rows 11
  @cols 18
  @maps 0..999_999

  # `board` maps {row, col} to a number, and popped tiles are no longer in it.
  defstruct [:map, :board, :prev_area, score: 0, combo: 0]

  @doc """
  A game on this map, or on a random one if there is no such map.
  """
  def new(map) when map in @maps do
    board =
      for row <- 0..(@rows - 1), col <- 0..(@cols - 1), into: %{} do
        {{row, col}, map_number(map, row * @cols + col)}
      end

    %Game{map: map, board: board}
  end

  def new(_no_map), do: @maps |> Enum.random() |> new()

  # SplitMix32: the state goes up by the same step for every cell, and the rest scrambles it.
  defp map_number(map, cell) do
    z = u32(map + (cell + 1) * 0x9E3779B9)
    z = u32(bxor(z, z >>> 16) * 0x21F0AAAD)
    z = u32(bxor(z, z >>> 15) * 0x735A2D97)
    z = bxor(z, z >>> 15)
    1 + ((z * 9) >>> 32)
  end

  defp u32(number), do: number &&& 0xFFFFFFFF

  @doc """
  The board as a list of rows, with `nil` where a tile was popped.
  """
  def rows(%Game{board: board}) do
    for row <- 0..(@rows - 1) do
      for col <- 0..(@cols - 1), do: board[{row, col}]
    end
  end

  @doc """
  Pops the tiles in the area if they add up to 10, and otherwise changes nothing.
  """
  def pop(%Game{} = game, %{left: left, right: right, lower: lower, upper: upper})
      when 0 <= left and left <= right and right < @cols and
             0 <= lower and lower <= upper and upper < @rows do
    tiles =
      for row <- lower..upper, col <- left..right, is_map_key(game.board, {row, col}) do
        {row, col}
      end

    if tiles |> Enum.map(&game.board[&1]) |> Enum.sum() == 10 do
      {:ok, pop_tiles(game, tiles)}
    else
      :error
    end
  end

  def pop(%Game{}, _area), do: :error

  defp pop_tiles(game, tiles) do
    area = bounds(tiles)
    area_points = area_points(area)

    {combo, combo_points} =
      if intersect?(area, game.prev_area) do
        {game.combo + 1, combo_points(game.combo + 1)}
      else
        {0, 0}
      end

    game = %{
      game
      | board: Map.drop(game.board, tiles),
        prev_area: area,
        combo: combo,
        score: game.score + length(tiles) + area_points + combo_points
    }

    popped = %{
      tiles: Enum.map(tiles, &Tuple.to_list/1),
      area: area,
      area_points: area_points,
      combo: combo,
      combo_points: combo_points,
      score: game.score
    }

    {game, popped}
  end

  defp bounds(tiles) do
    {lower, upper} = tiles |> Enum.map(&elem(&1, 0)) |> Enum.min_max()
    {left, right} = tiles |> Enum.map(&elem(&1, 1)) |> Enum.min_max()
    %{left: left, right: right, lower: lower, upper: upper}
  end

  defp area_points(area) do
    (area.right - area.left + 1) * (area.upper - area.lower + 1)
  end

  defp combo_points(combo) when combo < 6, do: trunc(:math.pow(combo, 1.5))
  defp combo_points(combo), do: combo * 2

  defp intersect?(_area, nil), do: false

  defp intersect?(a, b) do
    a.left <= b.right and b.left <= a.right and a.lower <= b.upper and b.lower <= a.upper
  end
end
