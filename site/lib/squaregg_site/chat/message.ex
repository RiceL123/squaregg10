defmodule SquareggSite.Chat.Message do
  use Ecto.Schema
  import Ecto.Changeset

  schema "chat" do
    field :user, :string
    field :message, :string

    timestamps(type: :utc_datetime)
  end

  # Who it is from isn't up to the form, so `user` is set on the struct.
  @doc false
  def changeset(message, attrs) do
    message
    |> cast(attrs, [:message])
    |> validate_required([:user, :message])
    # more doesn't fit in the column
    |> validate_length(:message, max: 255)
  end
end
