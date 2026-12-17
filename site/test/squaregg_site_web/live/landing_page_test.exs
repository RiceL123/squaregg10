defmodule SquareggSiteWeb.LandingPageTest do
  use SquareggSiteWeb.ConnCase

  import Phoenix.LiveViewTest

  alias SquareggSite.{Chat, Score}

  test "shows stored scores and chat messages", %{conn: conn} do
    {:ok, _} = Score.insert("egg", 10)
    {:ok, _} = Chat.insert("egg", "hello there")

    {:ok, _view, html} = live(conn, ~p"/")

    assert html =~ "score: 10"
    assert html =~ "message: hello there"
  end

  test "submitting a score adds it to the list", %{conn: conn} do
    {:ok, view, _html} = live(conn, ~p"/")
    refute has_element?(view, "#recent-score-container > div")

    view |> element("button", "Submit a score") |> render_click()

    assert has_element?(view, "#recent-score-container > div", "user: guest")
    assert render(view) =~ "uploaded a new score"
  end
end
