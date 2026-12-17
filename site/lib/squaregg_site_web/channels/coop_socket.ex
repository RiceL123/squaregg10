defmodule SquareggSiteWeb.CoopSocket do
  use Phoenix.Socket

  channel "coop", SquareggSiteWeb.CoopChannel

  @impl true
  def connect(_params, socket, _connect_info), do: {:ok, socket}

  @impl true
  def id(_socket), do: nil
end
