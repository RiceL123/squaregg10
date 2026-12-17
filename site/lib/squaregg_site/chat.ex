defmodule SquareggSite.Chat do
  @moduledoc """
  The chat on the front page.
  """

  import Ecto.Query, warn: false

  alias SquareggSite.Chat.Message
  alias SquareggSite.Repo

  @doc """
  Sends `{:created, message}` to the calling process for every new message.
  """
  def subscribe do
    Phoenix.PubSub.subscribe(SquareggSite.PubSub, "chat")
  end

  @doc """
  The newest messages, newest first.
  """
  def list_recent_messages(limit) do
    Repo.all(from m in Message, order_by: [desc: m.id], limit: ^limit)
  end

  @doc """
  Saves a message of this user, and tells everyone who subscribed.
  """
  def create_message(user, attrs) do
    with {:ok, message} <- %Message{user: user} |> Message.changeset(attrs) |> Repo.insert() do
      Phoenix.PubSub.broadcast(SquareggSite.PubSub, "chat", {:created, message})
      {:ok, message}
    end
  end

  @doc """
  A changeset for the form that a message is written in.
  """
  def change_message(attrs \\ %{}) do
    Message.changeset(%Message{}, attrs)
  end
end
