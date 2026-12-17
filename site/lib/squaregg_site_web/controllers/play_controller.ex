defmodule SquareggSiteWeb.PlayController do
  use SquareggSiteWeb, :controller

  # The page loads its files relative to /play/, so it only works with the slash at the end.
  def index(%{request_path: "/play"} = conn, _params), do: redirect(conn, to: "/play/")

  def index(conn, _params) do
    page = Application.app_dir(:squaregg_site, "priv/static/play/index.html")

    if File.exists?(page) do
      conn |> put_resp_content_type("text/html") |> send_file(200, page)
    else
      conn
      |> put_status(:not_found)
      |> text("The game isn't here yet. Start this server with ./scripts/host.sh to add it.")
    end
  end
end
