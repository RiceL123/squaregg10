defmodule SquareggSite.Coop.Random do
  @moduledoc """
  Random numbers that only depend on where they start, for the maps and the shuffle. They are
  SplitMix32, and the same as `Random` in `crates/squaregg_rules/src/puzzles/generator.rs`.
  """

  import Bitwise

  @step 0x9E3779B9

  @doc """
  A number from 0 up to but not including `count`, and where to go on.
  """
  def below(state, count) do
    # the state goes up by the same step for every number, and the rest scrambles it
    state = u32(state + @step)
    z = u32(bxor(state, state >>> 16) * 0x21F0AAAD)
    z = u32(bxor(z, z >>> 15) * 0x735A2D97)
    z = bxor(z, z >>> 15)
    {(z * count) >>> 32, state}
  end

  @doc """
  Where the number after `count` others starts.
  """
  def skip(state, count), do: u32(state + count * @step)

  @doc """
  Puts the list in another order.
  """
  def mix(list, state) do
    things = List.to_tuple(list)

    {things, state} =
      Enum.reduce((tuple_size(things) - 1)..1//-1, {things, state}, fn index, {things, state} ->
        {other, state} = below(state, index + 1)
        {swap(things, index, other), state}
      end)

    {Tuple.to_list(things), state}
  end

  defp swap(things, a, b) do
    things |> put_elem(a, elem(things, b)) |> put_elem(b, elem(things, a))
  end

  defp u32(number), do: number &&& 0xFFFFFFFF
end
