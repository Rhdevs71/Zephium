// WebView2 creates native tabs but may omit the tabs.create result. Keep native
// ownership and events; match URLs first, then FIFO when URLs are unavailable.
(() => {
  // The worker's `chrome` global can be replaced later (Proton Pass does);
  // keep the native objects seen at load time.
  const tabs = chrome.tabs;
  const runtime = chrome.runtime;
  if (!tabs?.create || !tabs.onCreated || !runtime) return;
  const create = tabs.create;
  const pending = [];
  const normalize = value => {
    if (typeof value !== 'string' || !value) return null;
    try { return new URL(value, runtime.getURL('/')).href; } catch { return null; }
  };
  const onCreated = tab => {
    if (!Number.isInteger(tab?.id)) return;
    const url = normalize(tab.pendingUrl || tab.url);
    const candidates = pending.filter(request => !request.tab);
    // A known mismatch may be a user-created tab: never return it merely
    // because it arrived first. FIFO is only for indistinguishable events.
    const request = (url && candidates.find(request => request.url === url)) ||
      candidates.find(request => !url || !request.url);
    if (request) {
      request.tab = tab;
      request.finish();
    }
  };
  tabs.create = function (properties, callback) {
    const promise = new Promise((resolve, reject) => {
      const request = {url: normalize(properties?.url), tab: null, nativeDone: false, finish: null};
      const remove = () => {
        clearTimeout(timer);
        const index = pending.indexOf(request);
        if (index !== -1) pending.splice(index, 1);
        if (!pending.length) tabs.onCreated.removeListener(onCreated);
      };
      request.finish = () => {
        if (!request.nativeDone || !request.tab) return;
        remove(); resolve(request.tab);
      };
      const timer = setTimeout(() => { remove(); reject(new Error('Native tab creation timed out')); }, 15000);
      if (!pending.length) tabs.onCreated.addListener(onCreated);
      pending.push(request);
      try {
        Reflect.apply(create, this, [properties, tab => {
          const error = runtime.lastError;
          if (error) { remove(); reject(new Error(error.message)); return; }
          request.nativeDone = true;
          if (Number.isInteger(tab?.id)) request.tab = tab;
          request.finish();
        }]);
      } catch (error) { remove(); reject(error); }
    });
    if (typeof callback !== 'function') return promise;
    promise.then(callback, error => {
      // Match the callback API's synchronous lastError lifetime.
      const descriptor = Object.getOwnPropertyDescriptor(runtime, 'lastError');
      try {
        Object.defineProperty(runtime, 'lastError', {configurable: true, value: {message: error.message}});
        callback();
      } finally {
        if (descriptor) Object.defineProperty(runtime, 'lastError', descriptor);
        else delete runtime.lastError;
      }
    });
  };
})();

// The host relays an explicit toolbar click through our own extension page.
// Native listeners stay registered so any future native action route still works.
(() => {
  const {action, tabs, runtime} = chrome;
  const event = action?.onClicked;
  if (!event || !runtime) return;
  const listeners = new Set();
  const add = event.addListener, remove = event.removeListener;
  event.addListener = function (listener) {
    Reflect.apply(add, this, [listener]); listeners.add(listener);
  };
  event.removeListener = function (listener) {
    Reflect.apply(remove, this, [listener]); listeners.delete(listener);
  };
  runtime.onMessage.addListener((message, sender, reply) => {
    if (sender.id !== runtime.id ||
        sender.url !== runtime.getURL('basunanda-windows-host/host.html') ||
        message?.__basunandaActionClick !== true || !Number.isInteger(message.tabId)) return;
    (async () => {
      const tab = await tabs.get(message.tabId);
      if (!await action.isEnabled(tab.id) || await action.getPopup({tabId: tab.id}))
        throw new Error('Action changed before click');
      for (const listener of [...listeners]) {
        try { Promise.resolve(listener(tab)).catch(() => {}); } catch { /* Other listeners still run. */ }
      }
      return {dispatched: true};
    })().then(reply, error => reply({error: String(error)}));
    return true;
  });
})();

// Native messaging: WebView2's extension runtime does not reach desktop
// companion apps, so the browser relays for extensions that declared
// nativeMessaging. Requests go worker -> owned host page -> browser IPC;
// the browser checks the reviewed grant, finds the registered host the way
// Chrome does, and owns the process. Nothing here grants access by itself:
// an extension without the permission declared never sees these functions,
// and one whose grant was not reviewed is refused by the browser.
(() => {
  const runtime = chrome.runtime;
  if (!runtime?.getManifest || !runtime.connect) return;
  let declared = false;
  try {
    declared = (runtime.getManifest().permissions || []).includes('nativeMessaging');
  } catch { return; }
  if (!declared) return;
  const sessions = new Map();
  let nextId = 1;
  const MAX_MESSAGE = 1024 * 1024;
  // A dedicated port, not runtime.sendMessage: requests carry cookies and
  // must reach only the owned host page, never every extension page.
  let relayPort = null;
  let relayQueue = [];
  let relayAttempts = 0;
  const settle = (session, reply) => {
    if (!sessions.delete(session.id)) return;
    if (session.kind === 'send') {
      if (reply.error) session.reject(new Error(reply.error));
      else session.resolve(reply.message);
    } else {
      session.disconnect(reply.error);
    }
  };
  const onReply = reply => {
    if (!reply || !Number.isInteger(reply.id)) return;
    relayAttempts = 0;
    const session = sessions.get(reply.id);
    if (!session) return;
    if (session.kind === 'port' && reply.message !== undefined && !reply.error && !reply.closed) {
      for (const listener of [...session.listeners]) {
        try { listener(reply.message, session.port); } catch { /* Listener errors stay theirs. */ }
      }
      return;
    }
    settle(session, reply);
  };
  const ensureRelay = () => {
    if (relayPort) return;
    let port;
    try { port = runtime.connect({name: '__basunandaNative'}); } catch { port = null; }
    if (!port) return relayFailed();
    relayPort = port;
    port.onMessage.addListener(onReply);
    port.onDisconnect.addListener(() => {
      if (relayPort === port) relayPort = null;
      if (relayQueue.length) relayFailed();
    });
    const queued = relayQueue;
    relayQueue = [];
    for (const payload of queued) {
      try { port.postMessage(payload); } catch { relayQueue.push(payload); }
    }
  };
  const relayFailed = () => {
    // The host page may still be loading when the worker first asks.
    if (++relayAttempts > 40) {
      const queued = relayQueue;
      relayQueue = [];
      relayAttempts = 0;
      for (const payload of queued) {
        const session = sessions.get(payload.id);
        if (session) settle(session, {error: 'Native host has exited.'});
      }
      return;
    }
    setTimeout(ensureRelay, 250);
  };
  const relay = payload => {
    relayQueue.push(payload);
    ensureRelay();
    if (relayPort && relayQueue.length) {
      const queued = relayQueue;
      relayQueue = [];
      for (const entry of queued) {
        try { relayPort.postMessage(entry); } catch { relayQueue.push(entry); }
      }
    }
  };
  const oversized = message => {
    try { return JSON.stringify(message).length > MAX_MESSAGE; } catch { return true; }
  };
  runtime.sendNativeMessage = function (host, message, callback) {
    const promise = new Promise((resolve, reject) => {
      if (typeof host !== 'string' || !host) {
        reject(new Error('Invalid native messaging host name specified.'));
        return;
      }
      if (oversized(message)) {
        reject(new Error('Message exceeded maximum allowed size.'));
        return;
      }
      const id = nextId++;
      sessions.set(id, {id, kind: 'send', resolve, reject});
      relay({op: 'send', id, host, message});
    });
    if (typeof callback !== 'function') return promise;
    promise.then(callback, error => {
      const descriptor = Object.getOwnPropertyDescriptor(runtime, 'lastError');
      try {
        Object.defineProperty(runtime, 'lastError', {configurable: true, value: {message: error.message}});
        callback();
      } finally {
        if (descriptor) Object.defineProperty(runtime, 'lastError', descriptor);
        else delete runtime.lastError;
      }
    });
  };
  runtime.connectNative = function (host) {
    const id = nextId++;
    const listeners = new Set();
    const disconnectListeners = new Set();
    const session = {id, kind: 'port', listeners, port: null, disconnect: () => {}};
    const port = {
      name: typeof host === 'string' ? host : '',
      sender: undefined,
      onMessage: {
        addListener: listener => listeners.add(listener),
        removeListener: listener => listeners.delete(listener),
        hasListener: listener => listeners.has(listener)
      },
      onDisconnect: {
        addListener: listener => disconnectListeners.add(listener),
        removeListener: listener => disconnectListeners.delete(listener),
        hasListener: listener => disconnectListeners.has(listener)
      },
      postMessage: message => {
        if (!sessions.has(id)) return;
        if (oversized(message)) {
          relay({op: 'disconnect', id});
          settle(session, {error: 'Message exceeded maximum allowed size.'});
          return;
        }
        relay({op: 'post', id, message});
      },
      disconnect: () => {
        if (!sessions.delete(id)) return;
        relay({op: 'disconnect', id});
      }
    };
    session.port = port;
    session.disconnect = error => {
      if (error) {
        const descriptor = Object.getOwnPropertyDescriptor(runtime, 'lastError');
        try {
          Object.defineProperty(runtime, 'lastError', {configurable: true, value: {message: error}});
          for (const listener of [...disconnectListeners]) {
            try { listener(port); } catch { /* Listener errors stay theirs. */ }
          }
        } finally {
          if (descriptor) Object.defineProperty(runtime, 'lastError', descriptor);
          else delete runtime.lastError;
        }
      } else {
        for (const listener of [...disconnectListeners]) {
          try { listener(port); } catch { /* Listener errors stay theirs. */ }
        }
      }
    };
    if (typeof host !== 'string' || !host) {
      queueMicrotask(() => session.disconnect('Invalid native messaging host name specified.'));
      return port;
    }
    sessions.set(id, session);
    relay({op: 'connect', id, host});
    return port;
  };
})();
