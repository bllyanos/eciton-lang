# The same server as ../server.swr, to compare the two.
defmodule PlugServer do
  use Application

  def start(_, _) do
    server = {Bandit, plug: PlugServer.Router, port: 18204, ip: {127, 0, 0, 1}, startup_log: false}
    Supervisor.start_link([server], strategy: :one_for_one)
  end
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
