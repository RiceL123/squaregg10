defmodule SquareggSiteWeb.CoopChannel do
  use SquareggSiteWeb, :channel

  alias SquareggSite.Coop.Room

  @impl true
  def join("coop", _payload, socket) do
    Process.monitor(Room)
    joined = Room.join()
    {:ok, joined, assign(socket, :player_id, joined.id)}
  end

  @impl true
  def handle_in("start", payload, socket) do
    Room.start_round(if is_map(payload), do: payload["map"])
    {:noreply, socket}
  end

  # Cursors move all the time, so they go straight to the other players instead of through the room.
  def handle_in("cursor", %{"x" => x, "y" => y, "selection" => selection}, socket)
      when is_number(x) and is_number(y) do
    if selection?(selection) do
      cursor = %{id: socket.assigns.player_id, x: x, y: y, selection: selection}
      broadcast_from!(socket, "cursor", cursor)
    end

    {:noreply, socket}
  end

  def handle_in(
        "pop",
        %{"left" => left, "right" => right, "lower" => lower, "upper" => upper},
        socket
      )
      when is_integer(left) and is_integer(right) and is_integer(lower) and is_integer(upper) do
    {:reply, Room.pop(%{left: left, right: right, lower: lower, upper: upper}), socket}
  end

  def handle_in("pop", _payload, socket), do: {:reply, :error, socket}

  def handle_in("shuffle", _payload, socket) do
    Room.shuffle()
    {:noreply, socket}
  end

  def handle_in(_event, _payload, socket), do: {:noreply, socket}

  @impl true
  def handle_info({:coop, event, payload}, socket) do
    push(socket, event, payload)
    {:noreply, socket}
  end

  # A restarted room doesn't know this player, so have the client join again.
  def handle_info({:DOWN, _ref, :process, _room, _reason}, socket) do
    {:stop, :room_down, socket}
  end

  defp selection?(nil), do: true
  defp selection?([_, _, _, _] = corners), do: Enum.all?(corners, &is_number/1)
  defp selection?(_other), do: false
end
