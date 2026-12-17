defmodule SquareggSite.Coop.Shuffle do
  @moduledoc """
  When nothing on the board adds up to 10 any more, the eggs that are left can shuffle.

  This has to move the same eggs to the same places as `crates/squaregg_rules/src/shuffle.rs`, so change both
  together. The board is the one of `SquareggSite.Coop.Game`.
  """

  import Bitwise

  alias SquareggSite.Coop.Random

  @rows 11
  @cols 18
  @target 10

  # The first tries only use the places where there are eggs already, which isn't always enough.
  @same_places 30
  @tries 300

  @doc """
  From where to where every egg goes that moves. It's nothing if there still is something to pop, or if that
  wouldn't help. Afterwards there is at least one pop.
  """
  def shuffle(board) do
    if can_pop?(board) or not can_add_up?(board) do
      []
    else
      # from the bottom row up, and every row from the left
      {from, numbers} = board |> Enum.sort() |> Enum.unzip()
      try_places(from, numbers, random_for(board), 0)
    end
  end

  @doc """
  Moves the eggs like that.
  """
  def move_eggs(board, moves) do
    # all of them are in the air before the first one lands
    eggs = for {from, to} <- moves, into: %{}, do: {to, Map.fetch!(board, from)}
    board |> Map.drop(Enum.map(moves, &elem(&1, 0))) |> Map.merge(eggs)
  end

  defp try_places(_from, _numbers, _random, @tries), do: []

  defp try_places(from, numbers, random, try) do
    {to, random} =
      if try < @same_places, do: Random.mix(from, random), else: empty_places(from, random)

    if to |> Enum.zip(numbers) |> Map.new() |> can_pop?() do
      for {from, to} <- Enum.zip(from, to), from != to, do: {from, to}
    else
      try_places(from, numbers, random, try + 1)
    end
  end

  # As many as there are eggs, anywhere on the board.
  defp empty_places(from, random) do
    {places, {random, _taken}} =
      Enum.map_reduce(from, {random, MapSet.new()}, fn _egg, {random, taken} ->
        {place, random} = empty_place(random, taken, 0)
        {place, {random, MapSet.put(taken, place)}}
      end)

    {places, random}
  end

  # Without an egg beside it, if there is such a place.
  defp empty_place(random, taken, try) do
    {row, random} = Random.below(random, @rows)
    {col, random} = Random.below(random, @cols)
    beside = [{row + 1, col}, {row, col + 1}, {row - 1, col}, {row, col - 1}]

    if {row, col} not in taken and (try > 100 or not Enum.any?(beside, &(&1 in taken))) do
      {{row, col}, random}
    else
      empty_place(random, taken, try + 1)
    end
  end

  # Whether the eggs in any rectangle add up.
  defp can_pop?(board) do
    rows =
      for row <- 0..(@rows - 1), do: for(col <- 0..(@cols - 1), do: Map.get(board, {row, col}, 0))

    can_pop_from?(rows)
  end

  defp can_pop_from?([]), do: false
  defp can_pop_from?([row | above]), do: can_pop_up?(row, above) or can_pop_from?(above)

  # `columns` is what every column adds up to so far.
  defp can_pop_up?(columns, above) do
    cond do
      any_run?(columns) -> true
      above == [] -> false
      true -> columns |> Enum.zip_with(hd(above), &+/2) |> can_pop_up?(tl(above))
    end
  end

  defp any_run?([]), do: false
  defp any_run?([_ | rest] = columns), do: run?(columns, @target) or any_run?(rest)

  defp run?(_columns, 0), do: true
  defp run?([column | rest], missing) when column <= missing, do: run?(rest, missing - column)
  defp run?(_columns, _missing), do: false

  # Whether some of the eggs add up. Five 9s never do, wherever they are.
  defp can_add_up?(board) do
    # every sum that is possible with the eggs so far is a bit
    sums =
      board
      |> Map.values()
      |> Enum.reduce(1, fn egg, sums -> (sums ||| sums <<< egg) &&& (2 <<< @target) - 1 end)

    (sums >>> @target &&& 1) == 1
  end

  # Where the random numbers start only depends on the board (FNV).
  defp random_for(board) do
    for row <- 0..(@rows - 1), col <- 0..(@cols - 1), reduce: 0x811C9DC5 do
      hash -> bxor(hash, Map.get(board, {row, col}, 0)) * 0x01000193 &&& 0xFFFFFFFF
    end
  end
end
