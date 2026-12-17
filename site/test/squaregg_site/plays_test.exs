defmodule SquareggSite.PlaysTest do
  use SquareggSite.DataCase

  alias SquareggSite.Plays

  test "the newest scores come first, and only as many as asked for" do
    for score <- 1..4, do: {:ok, _} = Plays.create_score("egg", %{score: score})

    assert for(score <- Plays.list_recent_scores(3), do: score.score) == [4, 3, 2]
  end

  test "everyone who subscribed hears about a new score" do
    Plays.subscribe()

    {:ok, score} = Plays.create_score("egg", %{score: 10})
    assert_receive {:created, ^score}
  end

  test "a score needs a number, and can't be given to someone else" do
    Plays.subscribe()

    assert {:error, changeset} = Plays.create_score("egg", %{score: "many"})
    assert errors_on(changeset) == %{score: ["is invalid"]}
    assert {:error, changeset} = Plays.create_score("egg", %{})
    assert errors_on(changeset) == %{score: ["can't be blank"]}
    refute_received {:created, _}

    assert {:ok, %{user: "egg"}} = Plays.create_score("egg", %{score: 1, user: "chicken"})
  end
end
