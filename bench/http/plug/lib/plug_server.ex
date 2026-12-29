# The same server as ../server.terium, to compare the two, and with WEBSOCKETS=15000 as ../../websocket/server.terium.
defmodule PlugServer do
  use Application

  def start(_, _) do
    server =
      if after_ms = System.get_env("WEBSOCKETS") do
        # A process that was silent for so long gives back what it does not need. Usually that is 15 s.
        sleepy = [genserver_options: [hibernate_after: String.to_integer(after_ms)]]
        {Bandit, plug: PlugServer.Sockets, port: 18210, startup_log: false, thousand_island_options: sleepy}
      else
        {Bandit, plug: PlugServer.Router, port: 18204, ip: {127, 0, 0, 1}, startup_log: false}
      end

    Supervisor.start_link([server], strategy: :one_for_one)
  end
end

defmodule PlugServer.Sockets do
  @behaviour Plug

  def init(options), do: options
  def call(conn, _), do: Plug.Conn.upgrade_adapter(conn, :websocket, {PlugServer.Echo, nil, []})
end

defmodule PlugServer.Echo do
  @behaviour WebSock

  def init(state), do: {:ok, state}
  def handle_in({text, opcode: :text}, state), do: {:push, {:text, text}, state}
  def handle_info(_, state), do: {:ok, state}
end

defmodule PlugServer.Router do
  use Plug.Router

  plug :match
  plug :dispatch

  get "/" do
    conn |> put_resp_content_type("text/plain") |> send_resp(200, "hello")
  end

  get "/users/:name" do
    send_json(conn, %{name: name, age: String.length(name)})
  end

  post "/echo" do
    {:ok, body, conn} = read_body(conn)

    case JSON.decode(body) do
      {:ok, value} -> send_json(conn, value)
      {:error, why} -> send_resp(conn, 400, inspect(why))
    end
  end

  match _ do
    send_resp(conn, 404, "Not Found")
  end

  defp send_json(conn, value) do
    conn |> put_resp_content_type("application/json") |> send_resp(200, JSON.encode_to_iodata!(value))
  end
end
