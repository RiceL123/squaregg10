defmodule SquareggSite.Coop.Room do
  @moduledoc """
  The one versus room of this server: who is in it and the round they are playing.

  Players are processes. Each one gets `{:coop, event, payload}` messages from when it joins until it exits.

  These don't go over the topic of the channel, as Phoenix only subscribes a channel to that once its `join` is
  done. What pops between the answer of `join/0` and then would be missing on the board of that player.
  """

  use GenServer

  alias SquareggSite.Coop.Game

  @countdown_ms 3_000
  @play_ms 200_000
  @no_stats %{points: 0, eggs: 0, area: 0, combos: 0, pops: 0, best_combo: 0, biggest_area: 0}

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

  @doc """
  Shuffles the tiles that are left for everyone. Players ask for that when they found nothing to pop for a while.
  It only happens if there really is nothing.
  """
  def shuffle do
    GenServer.cast(__MODULE__, :shuffle)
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

    joined = %{players: player_list(state), round: round_payload(state)}
    {:reply, Map.merge(player, joined), state}
  end

  def handle_call({:pop, area}, {pid, _tag}, state) do
    with %{^pid => player} <- state.players,
         true <- playing?(state.round),
         {:ok, {game, popped}} <- Game.pop(state.round.game, area) do
      stats = count(state.round.stats, player.number, popped)
      state = %{state | round: %{state.round | game: game, stats: stats}}
      popped = Map.merge(popped, %{player: player.id, stats: stats_payload(state)})
      broadcast(state, "popped", popped)
      {:reply, :ok, state}
    else
      _ -> {:reply, :error, state}
    end
  end

  @impl true
  def handle_cast({:start_round, map}, %{round: nil} = state) do
    starts_at = now() + @countdown_ms

    round = %{
      game: Game.new(map),
      # by player number, so someone who comes back goes on with theirs
      stats: %{},
      starts_at: starts_at,
      ends_at: starts_at + @play_ms,
      timer: :erlang.start_timer(@countdown_ms + @play_ms, self(), :finish)
    }

    state = %{state | round: round}
    broadcast(state, "round", round_payload(state))
    {:noreply, state}
  end

  def handle_cast({:start_round, _map}, state), do: {:noreply, state}

  def handle_cast(:shuffle, state) do
    with true <- playing?(state.round),
         {:ok, {game, moves}} <- Game.shuffle(state.round.game) do
      state = put_in(state.round.game, game)
      broadcast(state, "shuffled", %{moves: moves})
      {:noreply, state}
    else
      _ -> {:noreply, state}
    end
  end

  @impl true
  def handle_info({:timeout, timer, :finish}, %{round: %{timer: timer} = round} = state) do
    broadcast(state, "finished", %{score: round.game.score, stats: stats_payload(state)})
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

  # The game counts these too when it's without a server, in `team_stats.rs`.
  defp count(stats, number, popped) do
    eggs = length(popped.tiles)
    before = Map.get(stats, number, @no_stats)

    Map.put(stats, number, %{
      points: before.points + eggs + popped.area_points + popped.combo_points,
      eggs: before.eggs + eggs,
      area: before.area + popped.area_points,
      combos: before.combos + popped.combo_points,
      pops: before.pops + 1,
      best_combo: max(before.best_combo, popped.combo),
      biggest_area: max(before.biggest_area, popped.area_points)
    })
  end

  # Everyone who popped something or is here now.
  defp stats_payload(state) do
    here = for {_pid, player} <- state.players, into: %{}, do: {player.number, @no_stats}

    here
    |> Map.merge(state.round.stats)
    |> Enum.map(fn {number, stats} -> Map.put(stats, :player, number) end)
  end

  defp playing?(nil), do: false
  defp playing?(round), do: now() >= round.starts_at and now() < round.ends_at

  defp round_payload(%{round: nil}), do: nil

  defp round_payload(%{round: round} = state) do
    %{
      map: round.game.map,
      board: Game.rows(round.game),
      starts_in_ms: max(round.starts_at - now(), 0),
      left_ms: (round.ends_at - now()) |> max(0) |> min(@play_ms),
      score: round.game.score,
      stats: stats_payload(state)
    }
  end

  defp broadcast(state, event, payload) do
    for {pid, _player} <- state.players, do: send(pid, {:coop, event, payload})
  end

  defp now, do: System.monotonic_time(:millisecond)
end
