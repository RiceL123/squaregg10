defmodule SquareggSiteWeb.PlayControllerTest do
  use SquareggSiteWeb.ConnCase

  @play Path.join(:code.priv_dir(:squaregg_site), "static/play")

  # Keeps a copy of the game that scripts/host.sh may have put there.
  setup do
    kept = @play <> ".kept"
    if File.exists?(@play), do: File.rename!(@play, kept)

    on_exit(fn ->
      File.rm_rf!(@play)
      if File.exists?(kept), do: File.rename!(kept, @play)
    end)
  end

  test "serves the game", %{conn: conn} do
    File.mkdir_p!(Path.join(@play, "pkg"))
    File.write!(Path.join(@play, "index.html"), "the game")
    File.write!(Path.join(@play, "pkg/squaregg_bg.wasm"), "wasm")

    assert redirected_to(get(conn, "/play")) == "/play/"
    assert html_response(get(conn, "/play/"), 200) == "the game"

    wasm = get(conn, "/play/pkg/squaregg_bg.wasm")
    assert response(wasm, 200) == "wasm"
    assert get_resp_header(wasm, "content-type") == ["application/wasm"]
  end

  test "says what to do when the game isn't there", %{conn: conn} do
    assert text_response(get(conn, "/play/"), 404) =~ "./scripts/host.sh"
  end
end
