const { workspace } = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

exports.activate = () => {
  const command = workspace.getConfiguration("amerta").get("path");
  client = new LanguageClient("amerta", "amerta", { command, args: ["lsp"] }, { documentSelector: [{ scheme: "file", language: "amerta" }] });
  return client.start();
};

exports.deactivate = () => client?.stop();
