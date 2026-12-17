defmodule SquareggSite.Coop.ShuffleTest do
  use ExUnit.Case, async: true

  alias SquareggSite.Coop.{Game, Shuffle}

  # These eggs beside each other.
  defp row(numbers) do
    for {number, col} <- Enum.with_index(numbers), into: %{}, do: {{4, col}, number}
  end

  defp after_shuffle(board), do: Shuffle.move_eggs(board, Shuffle.shuffle(board))

  # The Rust tests have the same boards.
  test "the same board always shuffles in the same way as in the game" do
    assert after_shuffle(row([2, 9, 9, 9, 2, 9, 9, 6])) == row([9, 9, 9, 9, 9, 6, 2, 2])

    # only with three eggs, which never are alone in a rectangle here, so they go somewhere else
    block = %{{3, 3} => 3, {3, 4} => 9, {4, 3} => 4, {4, 4} => 3}
    assert after_shuffle(block) == %{{1, 17} => 9, {4, 16} => 3, {7, 8} => 3, {8, 12} => 4}
  end

  test "eggs that never add up stay where they are" do
    for numbers <- [[9, 9, 9, 9, 9], [8, 9, 3], [6, 6, 7, 8], [5], []] do
      assert Shuffle.shuffle(row(numbers)) == []
    end
  end

  test "nothing moves while there is something to pop" do
    assert Shuffle.shuffle(Game.new(7).board) == []
    assert Shuffle.shuffle(row([9, 5, 5, 9])) == []
  end
end
