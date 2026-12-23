#!/usr/bin/env bash
# Hosts versus games from this computer: serves the browser version of the game, and the server that
# connects its players. Needs Elixir. Set PORT to use another port than 4000.
set -euo pipefail
cd "$(dirname "$0")/.."

# build-web.sh copies index.html last, so without it there is no finished build.
[ -f target/pages/index.html ] || ./scripts/build-web.sh
play=site/priv/static/play
rm -rf "$play"
# The server tells by the size and time of a file whether a browser still has the right one, so keep
# the times. Otherwise everyone downloads the whole game again each time this starts.
cp -rp target/pages "$play"
# Friends download the game through this computer's upload, and this makes it three times smaller.
gzip -kr "$play"
# This one is packed already.
rm "$play/pkg/squaregg_bg.wasm.br.gz"

export MIX_ENV=prod PHX_LAN=true PORT="${PORT:-4000}"
# PHX_LAN changes what is compiled, and Mix doesn't notice, so keep this build apart from a normal one.
export MIX_BUILD_PATH=_build/host
export SECRET_KEY_BASE="${SECRET_KEY_BASE:-$(head -c 64 /dev/urandom | base64 | tr -d '\n')}"
if [ -z "${DATABASE_URL:-}" ]; then
  export DATABASE_URL=ecto://postgres:postgres@localhost/squaregg_site_dev
  # Versus works without a database, so don't keep logging that there isn't one.
  export ERL_AFLAGS="-kernel logger \"[{module_level,none,['Elixir.DBConnection.Connection']}]\" ${ERL_AFLAGS:-}"
fi

cd site
mix local.hex --if-missing --force
mix local.rebar --if-missing --force
mix deps.get --only prod
mix compile

# The IPv4 addresses of this computer, without the ones that only Docker and virtual machines use.
addresses=$(elixir -e '
  {:ok, interfaces} = :inet.getifaddrs()

  for {name, options} <- interfaces,
      :loopback not in options[:flags],
      not String.match?(to_string(name), ~r/^(docker|br-|veth|virbr)/),
      {:addr, {_, _, _, _} = address} <- options do
    IO.puts(:inet.ntoa(address))
  end
')
export PHX_HOST="${PHX_HOST:-$(head -n 1 <<< "${addresses:-localhost}")}"

echo
echo "Open the game on this computer:"
echo "  http://localhost:$PORT/play/"
echo "Friends on the same network open:"
for address in $addresses; do echo "  http://$address:$PORT/play/"; done
echo "Friends elsewhere: forward TCP port $PORT on your router to this computer, and give them"
echo "  http://<your public IP address>:$PORT/play/"
echo "Press Ctrl+C twice to stop."
echo

exec mix phx.server
