defmodule SquareggSite.Plays do
  @moduledoc """
  The scores that players got.
  """

  import Ecto.Query, warn: false

  alias SquareggSite.Plays.Score
  alias SquareggSite.Repo

  @doc """
  Sends `{:created, score}` to the calling process for every new score.
  """
  def subscribe do
    Phoenix.PubSub.subscribe(SquareggSite.PubSub, "recent_scores")
  end

  @doc """
  The newest scores, newest first.
  """
  def list_recent_scores(limit) do
    Repo.all(from s in Score, order_by: [desc: s.id], limit: ^limit)
  end

  @doc """
  Saves a score of this user, and tells everyone who subscribed.
  """
  def create_score(user, attrs) do
    with {:ok, score} <- %Score{user: user} |> Score.changeset(attrs) |> Repo.insert() do
      Phoenix.PubSub.broadcast(SquareggSite.PubSub, "recent_scores", {:created, score})
      {:ok, score}
    end
  end
end
