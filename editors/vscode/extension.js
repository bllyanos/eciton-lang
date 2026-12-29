const { workspace } = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

exports.activate = () => {
  const command = workspace.getConfiguration("terium").get("path");
  client = new LanguageClient("terium", "terium", { command, args: ["lsp"] }, { documentSelector: [{ scheme: "file", language: "terium" }] });
  return client.start();
};

exports.deactivate = () => client?.stop();
