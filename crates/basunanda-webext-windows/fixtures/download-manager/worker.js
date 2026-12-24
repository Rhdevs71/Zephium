// Minimal download-manager shape: observe a browser download, hand it to a
// desktop companion over native messaging, and cancel the browser copy
// only after the companion accepts. The result is stored for the popup.
const HOST = 'app.basunanda.download-manager-fixture';
const record = result => chrome.storage.local.set({lastNativeResult: result});

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({
    id: 'basunanda-download-manager-fixture',
    title: 'Download with fixture companion',
    contexts: ['link']
  });
});

chrome.contextMenus.onClicked.addListener(async (info) => {
  if (!info.linkUrl) return;
  try {
    const reply = await chrome.runtime.sendNativeMessage(HOST, {
      url: info.linkUrl,
      referrer: info.pageUrl || ''
    });
    record({ok: true, via: 'contextMenu', reply});
  } catch (error) {
    record({ok: false, via: 'contextMenu', error: String(error?.message || error)});
  }
});

chrome.downloads.onCreated.addListener(async (item) => {
  try {
    const reply = await chrome.runtime.sendNativeMessage(HOST, {
      url: item.finalUrl || item.url,
      referrer: item.referrer || '',
      filename: item.filename || '',
      size: item.fileSize,
      type: item.mime || ''
    });
    if (reply?.accepted) await chrome.downloads.cancel(item.id);
    record({ok: true, via: 'downloads.onCreated', reply});
  } catch (error) {
    record({ok: false, via: 'downloads.onCreated', error: String(error?.message || error)});
  }
});
