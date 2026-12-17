defmodule SquareggSiteWeb.LandingPage do
  use SquareggSiteWeb, :live_view

  alias SquareggSite.{Chat, Plays}

  # how many are on the page
  @scores 5
  @messages 50

  def mount(_params, _session, socket) do
    if connected?(socket) do
      Plays.subscribe()
      Chat.subscribe()
    end

    {:ok,
     socket
     |> assign(:user, "guest" <> Integer.to_string(:rand.uniform(9_999_999)))
     |> assign(:message_form, to_form(Chat.change_message()))
     |> stream(:recent_scores, Plays.list_recent_scores(@scores))
     |> stream(:chat, Chat.list_recent_messages(@messages))}
  end

  def render(assigns) do
    ~H"""
    <Layouts.app flash={@flash}>
      <div>Something is here</div>
      <div>{@user}</div>

      <div class="flex justify-around">
        <div>
          <button phx-click="submit-score" class="bg-yellow-200 text-black p-2 rounded">Submit a score</button>
          <h2 class="font-bold text-2xl">Recent Scores</h2>
          <div id="recent-score-container" phx-update="stream" class="flex flex-col gap-2">
            <div :for={{id, score} <- @streams.recent_scores} id={id} class="bg-base-300 p-2">
              <div>id: {id}</div>
              <div>user: {score.user}</div>
              <div>score: {score.score}</div>
              <div>{score.inserted_at}</div>
            </div>
          </div>
        </div>

        <div>
          <h2 class="font-bold text-2xl">Chat</h2>
          <div id="chat-container" phx-update="stream" class="flex flex-col gap-2">
            <div :for={{id, message} <- @streams.chat} id={id} class="bg-base-200 p-2">
              <div>id: {id}</div>
              <div>user: {message.user}</div>
              <div>message: {message.message}</div>
              <div>{message.inserted_at}</div>
            </div>
          </div>

          <.form
            for={@message_form}
            id="message-form"
            phx-change="validate-message"
            phx-submit="send-message"
            class="flex items-start"
          >
            <.input
              field={@message_form[:message]}
              class="bg-base-200 p-2 text-base"
              aria-label="Message"
              autocomplete="off"
            />
            <button class="px-1 py-3">Send</button>
          </.form>
        </div>
      </div>
    </Layouts.app>
    """
  end

  # Only for trying out the page: the game doesn't send its scores yet.
  def handle_event("submit-score", _params, socket) do
    {:ok, _score} = Plays.create_score(socket.assigns.user, %{score: :rand.uniform(100)})
    {:noreply, socket}
  end

  def handle_event("validate-message", %{"message" => params}, socket) do
    form = params |> Chat.change_message() |> to_form(action: :validate)
    {:noreply, assign(socket, :message_form, form)}
  end

  def handle_event("send-message", %{"message" => params}, socket) do
    changeset =
      case Chat.create_message(socket.assigns.user, params) do
        {:ok, _message} -> Chat.change_message()
        {:error, changeset} -> changeset
      end

    {:noreply, assign(socket, :message_form, to_form(changeset))}
  end

  def handle_info({:created, %Plays.Score{} = score}, socket) do
    {:noreply,
     socket
     |> stream_insert(:recent_scores, score, at: 0, limit: @scores)
     |> put_flash(:info, "#{score.user} uploaded a new score")}
  end

  def handle_info({:created, %Chat.Message{} = message}, socket) do
    {:noreply, stream_insert(socket, :chat, message, at: 0, limit: @messages)}
  end
end
