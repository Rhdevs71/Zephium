document.documentElement.dataset.basunandaExtension = chrome.runtime.id;
chrome.runtime.sendMessage({op: "ping"}).then(result => {
  document.documentElement.dataset.basunandaWorker = JSON.stringify(result);
}).catch(error => {
  document.documentElement.dataset.basunandaWorkerError = String(error);
});
