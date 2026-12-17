defmodule SquareggSiteWeb.LandingPageTest do
  use SquareggSiteWeb.ConnCase

  import Phoenix.LiveViewTest

  alias SquareggSite.{Chat, Plays}

  defp submit_score(view), do: view |> element("button", "Submit a score") |> render_click()

  test "shows stored scores and chat messages", %{conn: conn} do
    {:ok, _} = Plays.create_score("egg", %{score: 10})
    {:ok, _} = Chat.create_message("egg", %{message: "hello there"})

    {:ok, view, _html} = live(conn, ~p"/")

    assert has_element?(view, "#recent-score-container > div", "score: 10")
    assert has_element?(view, "#chat-container > div", "message: hello there")
  end

  test "submitting a score adds it to everyone's list, and says who it is from", %{conn: conn} do
    {:ok, view, _html} = live(conn, ~p"/")
    {:ok, other, _html} = live(conn, ~p"/")
    refute has_element?(other, "#recent-score-container > div")

    submit_score(view)

    [%{user: user}] = Plays.list_recent_scores(5)
    assert has_element?(view, "#recent-score-container > div", "user: #{user}")
    assert has_element?(other, "#recent-score-container > div", "user: #{user}")
    assert has_element?(other, "#flash-info", "#{user} uploaded a new score")
  end

  test "only the newest scores are on the page", %{conn: conn} do
    for score <- 101..106, do: {:ok, _} = Plays.create_score("egg", %{score: score})

    {:ok, view, html} = live(conn, ~p"/")

    refute html =~ "score: 101"
    assert html =~ "score: 102"

    submit_score(view)
    refute has_element?(view, "#recent-score-container > div", "score: 102")
    assert has_element?(view, "#recent-score-container > div", "score: 103")
  end
end
