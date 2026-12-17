defmodule SquareggSite.Plays.Score do
  use Ecto.Schema
  import Ecto.Changeset

  schema "scores" do
    field :user, :string
    field :score, :integer

    timestamps(type: :utc_datetime)
  end

  # Who it is from isn't up to the form, so `user` is set on the struct.
  @doc false
  def changeset(score, attrs) do
    score
    |> cast(attrs, [:score])
    |> validate_required([:user, :score])
  end
end
