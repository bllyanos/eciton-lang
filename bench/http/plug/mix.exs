defmodule PlugServer.MixProject do
  use Mix.Project

  def project do
    [app: :plug_server, version: "0.0.0", elixir: "~> 1.18", deps: [{:bandit, "~> 1.0"}, {:plug, "~> 1.0"}]]
  end

  def application, do: [mod: {PlugServer, []}, extra_applications: [:logger]]
end
