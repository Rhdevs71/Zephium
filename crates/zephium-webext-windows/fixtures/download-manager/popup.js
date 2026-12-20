chrome.storage.local.get('lastNativeResult').then(({lastNativeResult}) => {
  if (lastNativeResult) {
    document.getElementById('result').textContent = JSON.stringify(lastNativeResult, null, 2);
  }
});
