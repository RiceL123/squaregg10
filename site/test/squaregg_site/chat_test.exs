defmodule SquareggSite.ChatTest do
  use SquareggSite.DataCase

  alias SquareggSite.Chat

  test "the newest messages come first, and only as many as asked for" do
    for message <- ~w(a b c), do: {:ok, _} = Chat.create_message("egg", %{message: message})

    assert for(message <- Chat.list_recent_messages(2), do: message.message) == ["c", "b"]
  end

  test "everyone who subscribed hears about a new message" do
    Chat.subscribe()

    {:ok, message} = Chat.create_message("egg", %{message: "hello"})
    assert_receive {:created, ^message}
  end

  test "a message can't be empty or longer than fits, or come from someone else" do
    assert {:error, changeset} = Chat.create_message("egg", %{message: " "})
    assert errors_on(changeset) == %{message: ["can't be blank"]}

    assert {:ok, _} = Chat.create_message("egg", %{message: String.duplicate("é", 255)})

    assert {:error, changeset} =
             Chat.create_message("egg", %{message: String.duplicate("é", 256)})

    assert errors_on(changeset) == %{message: ["should be at most 255 character(s)"]}

    assert {:ok, %{user: "egg"}} =
             Chat.create_message("egg", %{message: "hello", user: "chicken"})
  end
end
