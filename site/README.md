# SquareggSite

To start your Phoenix server:

* Run `mix setup` to install and setup dependencies
* Start Phoenix endpoint with `mix phx.server` or inside IEx with `iex -S mix phx.server`

Now you can visit [`localhost:4000`](http://localhost:4000) from your browser.

Ready to run in production? Please [check our deployment guides](https://phoenix.hexdocs.pm/deployment.html).

## Hosting a versus game

One player runs the server on their own computer, from the root of the repository:

```sh
./scripts/host.sh   # PORT=5000 ./scripts/host.sh to use another port than 4000
```

This needs Elixir, and the tools for [building the browser version of the game](../README.md#the-game) if it isn't in
`target/pages` yet. The script uses the build that is there, so run `./scripts/build-web.sh` again after changing the game.
PostgreSQL doesn't have to be running: without it, only the front page with the scores and the chat fails.

* **On the same network:** friends open one of the addresses that the script prints, such as
  `http://192.168.1.20:4000/play/`. If it doesn't load, let the port through this computer's firewall.
* **Over the internet:** forward the TCP port on your router to this computer. Friends open
  `http://<your public IP address>:4000/play/`.

Everyone who opens the address plays on the same board. There is no password and the connection isn't encrypted, so
remove the port forwarding when you are done.

## Learn more

* Official website: https://www.phoenixframework.org/
* Guides: https://phoenix.hexdocs.pm/overview.html
* Docs: https://phoenix.hexdocs.pm
* Forum: https://elixirforum.com/c/phoenix-forum
* Source: https://github.com/phoenixframework/phoenix
