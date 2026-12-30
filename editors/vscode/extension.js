const { workspace } = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

exports.activate = () => {
  const command = workspace.getConfiguration("eciton").get("path");
  client = new LanguageClient("eciton", "eciton", { command, args: ["lsp"] }, { documentSelector: [{ scheme: "file", language: "eciton" }] });
  return client.start();
};

exports.deactivate = () => client?.stop();
