const { workspace } = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

exports.activate = () => {
  const command = workspace.getConfiguration("swarm").get("path");
  client = new LanguageClient("swarm", "swarm", { command, args: ["lsp"] }, { documentSelector: [{ scheme: "file", language: "swarm" }] });
  return client.start();
};

exports.deactivate = () => client?.stop();
