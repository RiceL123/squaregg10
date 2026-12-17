defmodule SquareggSiteWeb.PageControllerTest do
  use SquareggSiteWeb.ConnCase

  test "GET /", %{conn: conn} do
    conn = get(conn, ~p"/")
    assert html_response(conn, 200) =~ "Recent Scores"
  end
end
