defmodule SquareggSiteWeb.CoopChannelTest do
  use ExUnit.Case

  import Phoenix.ChannelTest

  alias SquareggSite.Coop.{Game, Room}
  alias SquareggSiteWeb.CoopSocket

  @endpoint SquareggSiteWeb.Endpoint

  @no_stats %{
    player: nil,
    points: 0,
    eggs: 0,
    area: 0,
    combos: 0,
    pops: 0,
    best_combo: 0,
    biggest_area: 0
  }

  # Restarting the room also stops the previous test's channels, which log that the room is down.
  @moduletag :capture_log

  setup do
    :ok = Supervisor.terminate_child(SquareggSite.Supervisor, Room)
    {:ok, _pid} = Supervisor.restart_child(SquareggSite.Supervisor, Room)
    :ok
  end

  defp join_room do
    {:ok, joined, socket} = CoopSocket |> socket() |> subscribe_and_join("coop")
    {joined, socket}
  end

  # Starts a round, skips its countdown and puts these numbers at the left of the bottom row.
  defp start_playing(socket, numbers) do
    push(socket, "start", %{})
    assert_push "round", %{starts_in_ms: _}

    :sys.replace_state(Room, fn state ->
      row = for {number, col} <- Enum.with_index(numbers), into: %{}, do: {{0, col}, number}

      state
      |> update_in([:round, :game, Access.key(:board)], &Map.merge(&1, row))
      |> put_in([:round, :starts_at], System.monotonic_time(:millisecond))
    end)
  end

  test "players get the lowest free number and hear who joins and leaves" do
    {first, first_socket} = join_room()
    assert %{number: 1, round: nil, players: [%{number: 1}]} = first
    assert_push "players", %{players: [_]}

    {second, _} = join_room()
    assert second.number == 2
    assert Enum.map(second.players, & &1.id) == [first.id, second.id]
    for _ <- 1..2, do: assert_push("players", %{players: [_, _]})

    Process.unlink(first_socket.channel_pid)
    leave(first_socket)
    assert_push "players", %{players: [left]}
    assert left == %{id: second.id, number: 2}

    assert {%{number: 1}, _} = join_room()
  end

  test "starting a round sends everyone the board, once" do
    {_, socket} = join_room()
    join_room()

    push(socket, "start", %{})

    for _ <- 1..2 do
      assert_push "round", %{
        map: map,
        board: board,
        starts_in_ms: starts_in,
        left_ms: 200_000,
        score: 0
      }

      assert board == Game.rows(Game.new(map))
      assert starts_in in 1..3000
    end

    push(socket, "start", %{})
    refute_push "round", _

    assert {%{round: %{left_ms: 200_000}}, _} = join_room()
  end

  test "a round can be started on a map, which late players hear about too" do
    {_, socket} = join_room()
    board = Game.rows(Game.new(123_456))

    push(socket, "start", %{map: 123_456})
    assert_push "round", %{map: 123_456, board: ^board}
    assert {%{round: %{map: 123_456, board: ^board}}, _} = join_room()
  end

  test "an invalid map starts a round on a random one" do
    {_, socket} = join_room()

    push(socket, "start", %{map: "123456"})
    assert_push "round", %{map: map}
    assert map in 0..999_999
  end

  test "everyone hears about popped tiles, and nobody can pop them again" do
    {first, first_socket} = join_room()
    {_, second_socket} = join_room()
    start_playing(first_socket, [3, 7, 1])
    area = %{left: 0, right: 1, lower: 0, upper: 0}

    assert_reply push(first_socket, "pop", area), :ok, %{}

    for _ <- 1..2 do
      assert_push "popped", popped

      assert popped == %{
               player: first.id,
               tiles: [[0, 0], [0, 1]],
               area: area,
               area_points: 2,
               combo: 0,
               combo_points: 0,
               score: 4,
               stats: [
                 %{@no_stats | player: 1, points: 4, eggs: 2, area: 2, pops: 1, biggest_area: 2},
                 %{@no_stats | player: 2}
               ]
             }
    end

    assert_reply push(second_socket, "pop", area), :error, %{}
    refute_push "popped", _

    assert {%{round: round}, _} = join_room()
    assert %{starts_in_ms: 0, score: 4, board: [[nil, nil, 1 | _] | _]} = round
    assert [%{player: 1, points: 4}, %{player: 2, points: 0}, %{player: 3}] = round.stats
  end

  test "everyone hears how the eggs shuffle, also late players" do
    {_, socket} = join_room()
    {_, other_socket} = join_room()
    start_playing(socket, [])

    board = %{{0, 0} => 3, {0, 1} => 7, {4, 0} => 5, {4, 1} => 9, {4, 2} => 5}
    :sys.replace_state(Room, &put_in(&1, [:round, :game, Access.key(:board)], board))
    # not while there is something to pop
    push(socket, "shuffle", %{})
    assert_reply push(socket, "pop", %{left: 0, right: 1, lower: 0, upper: 0}), :ok
    refute_push "shuffled", _

    # both of them found nothing for a while, but it only happens once
    push(socket, "shuffle", %{})
    push(other_socket, "shuffle", %{})
    assert_push "shuffled", %{moves: [[[_, _], [_, _]] | _] = moves}
    assert_push "shuffled", %{moves: ^moves}
    refute_push "shuffled", _

    assert {%{round: round}, _} = join_room()
    assert round.board == Game.rows(:sys.get_state(Room).round.game)

    for [[row, col], [to_row, to_col]] <- moves do
      assert round.board |> Enum.at(to_row) |> Enum.at(to_col) == board[{row, col}]
    end
  end

  test "nothing is missed between getting the board and joining the channel" do
    {_, socket} = join_room()
    start_playing(socket, [3, 7])

    # like the channel does before Phoenix has subscribed it to the topic
    assert %{round: %{board: [[3, 7 | _] | _]}} = Room.join()
    assert_reply push(socket, "pop", %{left: 0, right: 1, lower: 0, upper: 0}), :ok

    assert_receive {:coop, "popped", %{tiles: [[0, 0], [0, 1]]}}
  end

  test "nothing pops without a round or during the countdown" do
    {_, socket} = join_room()
    area = %{left: 0, right: 0, lower: 0, upper: 0}
    assert_reply push(socket, "pop", area), :error

    push(socket, "start", %{})
    assert_push "round", _

    :sys.replace_state(Room, fn state ->
      put_in(state, [:round, :game, Access.key(:board), {0, 0}], 10)
    end)

    assert_reply push(socket, "pop", area), :error
  end

  test "the round finishes when its time is up, and another can start" do
    {_, socket} = join_room()
    start_playing(socket, [])

    send(Room, {:timeout, :sys.get_state(Room).round.timer, :finish})
    assert_push "finished", %{score: 0}

    push(socket, "start", %{})
    assert_push "round", _
  end

  test "the end says who did what, also of players who left or did nothing" do
    {_, first} = join_room()
    {_, second} = join_room()
    join_room()
    start_playing(first, [3, 7, 4, 6, 5])

    for {socket, left} <- [{first, 0}, {second, 2}] do
      area = %{left: left, right: left + 1, lower: 0, upper: 0}
      assert_reply push(socket, "pop", area), :ok
    end

    # the third pop overlaps the second one
    :sys.replace_state(Room, &put_in(&1, [:round, :game, Access.key(:board), {0, 3}], 5))
    assert_reply push(second, "pop", %{left: 3, right: 4, lower: 0, upper: 0}), :ok

    Process.unlink(second.channel_pid)
    assert_reply leave(second), :ok
    send(Room, {:timeout, :sys.get_state(Room).round.timer, :finish})
    assert_push "finished", %{score: 14, stats: stats}

    assert Enum.sort_by(stats, & &1.player) == [
             %{@no_stats | player: 1, points: 4, eggs: 2, area: 2, pops: 1, biggest_area: 2},
             %{
               player: 2,
               points: 10,
               eggs: 4,
               area: 4,
               combos: 2,
               pops: 2,
               best_combo: 1,
               biggest_area: 2
             },
             %{@no_stats | player: 3}
           ]
  end

  test "the round is dropped when the last player leaves" do
    {_, socket} = join_room()
    start_playing(socket, [])
    timer = :sys.get_state(Room).round.timer

    Process.unlink(socket.channel_pid)
    assert_reply leave(socket), :ok

    assert %{players: players, round: nil} = wait_for_empty_room()
    assert players == %{}
    assert :erlang.read_timer(timer) == false
    assert {%{round: nil}, _} = join_room()
  end

  test "cursors only reach the other players" do
    {first, socket} = join_room()
    join_room()

    push(socket, "cursor", %{x: 1.5, y: 2, selection: [0, 0, 3, 1.5]})
    assert_push "cursor", cursor
    assert cursor == %{id: first.id, x: 1.5, y: 2, selection: [0, 0, 3, 1.5]}

    push(socket, "cursor", %{x: 1, y: 2, selection: nil})
    assert_push "cursor", %{selection: nil}
    refute_push "cursor", _
  end

  test "malformed payloads are dropped" do
    {_, socket} = join_room()
    join_room()
    start_playing(socket, [3, 7])

    for payload <- [
          %{},
          %{x: 1, y: 2},
          %{x: "1", y: 2, selection: nil},
          %{x: 1, y: true, selection: nil},
          %{x: 1, y: 2, selection: [1, 2, 3]},
          %{x: 1, y: 2, selection: [1, 2, 3, "4"]},
          %{x: 1, y: 2, selection: %{left: 1}}
        ] do
      push(socket, "cursor", payload)
    end

    push(socket, "nonsense", %{})

    for payload <- [
          %{},
          %{left: 0, right: 1, lower: 0},
          %{left: 0, right: 1.0, lower: 0, upper: 0},
          %{left: 0, right: "1", lower: 0, upper: 0},
          %{left: nil, right: 1, lower: 0, upper: 0},
          %{left: 0, right: 1, lower: -1, upper: 0},
          %{left: 0, right: 1_000_000_000_000, lower: 0, upper: 0}
        ] do
      assert_reply push(socket, "pop", payload), :error, %{}
    end

    refute_push "cursor", _
    assert_reply push(socket, "pop", %{left: 0, right: 1, lower: 0, upper: 0}), :ok
  end

  test "the channel stops when the room does, so that the client joins again" do
    {_, socket} = join_room()
    Process.unlink(socket.channel_pid)
    channel = Process.monitor(socket.channel_pid)

    Process.exit(Process.whereis(Room), :kill)

    assert_receive {:DOWN, ^channel, :process, _, :room_down}
  end

  defp wait_for_empty_room do
    case :sys.get_state(Room) do
      %{players: players} = state when players == %{} -> state
      _ -> wait_for_empty_room()
    end
  end
end
