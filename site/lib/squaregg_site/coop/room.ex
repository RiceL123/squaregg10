defmodule SquareggSite.Coop.Room do
  @moduledoc """
  The one co-op room of this server: who is in it and the round they are playing.

  Players are processes. Each one gets `{:coop, event, payload}` messages from when it joins until it exits.
  """

  use GenServer

  alias SquareggSite.Coop.Game

  @countdown_ms 3_000
  @play_ms 200_000

  def start_link(_opts) do
    GenServer.start_link(__MODULE__, nil, name: __MODULE__)
  end

  @doc """
  Adds the calling process as a player.
  """
  def join do
    GenServer.call(__MODULE__, :join)
  end

  @doc """
  Starts a round, unless there is one already. Without a valid map it's on a random one.
  """
  def start_round(map) do
    GenServer.cast(__MODULE__, {:start_round, map})
  end

  @doc """
  Pops the tiles in the area for the calling player. Returns `:error` if they can't be popped.
  """
  def pop(area) do
    GenServer.call(__MODULE__, {:pop, area})
  end

  @impl true
  def init(_arg) do
    {:ok, %{players: %{}, round: nil}}
  end

  @impl true
  def handle_call(:join, {pid, _tag}, state) do
    Process.monitor(pid)

    player = %{
      id: Integer.to_string(System.unique_integer([:positive])),
      number: free_number(state.players)
    }

    state = put_in(state.players[pid], player)
    broadcast(state, "players", %{players: player_list(state)})

    joined = %{players: player_list(state), round: round_payload(state.round)}
    {:reply, Map.merge(player, joined), state}
  end

  def handle_call({:pop, area}, {pid, _tag}, state) do
    with %{^pid => player} <- state.players,
         true <- playing?(state.round),
         {:ok, {game, popped}} <- Game.pop(state.round.game, area) do
      broadcast(state, "popped", Map.put(popped, :player, player.id))
      {:reply, :ok, put_in(state.round.game, game)}
    else
      _ -> {:reply, :error, state}
    end
  end

  @impl true
  def handle_cast({:start_round, map}, %{round: nil} = state) do
    starts_at = now() + @countdown_ms

    round = %{
      game: Game.new(map),
      starts_at: starts_at,
      ends_at: starts_at + @play_ms,
      timer: :erlang.start_timer(@countdown_ms + @play_ms, self(), :finish)
    }

    broadcast(state, "round", round_payload(round))
    {:noreply, %{state | round: round}}
  end

  def handle_cast({:start_round, _map}, state), do: {:noreply, state}

  @impl true
  def handle_info({:timeout, timer, :finish}, %{round: %{timer: timer} = round} = state) do
    broadcast(state, "finished", %{score: round.game.score})
    {:noreply, %{state | round: nil}}
  end

  # The timer of a round that was dropped just as it went off.
  def handle_info({:timeout, _timer, :finish}, state), do: {:noreply, state}

  def handle_info({:DOWN, _ref, :process, pid, _reason}, state) do
    state = %{state | players: Map.delete(state.players, pid)}

    if state.players == %{} do
      if state.round, do: :erlang.cancel_timer(state.round.timer)
      {:noreply, %{state | round: nil}}
    else
      broadcast(state, "players", %{players: player_list(state)})
      {:noreply, state}
    end
  end

  defp free_number(players) do
    taken = for {_pid, player} <- players, do: player.number
    1 |> Stream.iterate(&(&1 + 1)) |> Enum.find(&(&1 not in taken))
  end

  defp player_list(state) do
    state.players |> Map.values() |> Enum.sort_by(& &1.number)
  end

  defp playing?(nil), do: false
  defp playing?(round), do: now() >= round.starts_at and now() < round.ends_at

  defp round_payload(nil), do: nil

  defp round_payload(round) do
    %{
      map: round.game.map,
      board: Game.rows(round.game),
      starts_in_ms: max(round.starts_at - now(), 0),
      left_ms: (round.ends_at - now()) |> max(0) |> min(@play_ms),
      score: round.game.score
    }
  end

  defp broadcast(state, event, payload) do
    for {pid, _player} <- state.players, do: send(pid, {:coop, event, payload})
  end

  defp now, do: System.monotonic_time(:millisecond)
end
