// WebView2 has no browser UI for Chromium's optional-permission prompt: the
// native request creates a hidden modal frame and disables the owner window.
// Basunanda therefore removes ungranted optional declarations from the prepared
// Windows manifest and grants them only from its extension manager. Chromium
// then rejects a runtime request as undeclared; present that controlled
// refusal as the ordinary `false` answer extensions already handle.
(() => {
  const permissions = globalThis.chrome?.permissions;
  const request = permissions?.request;
  if (typeof request !== 'function') return;
  if (globalThis.location && location.protocol !== 'chrome-extension:') return;

  const undeclared = error =>
    /only permissions specified in the manifest may be requested/i.test(
      String(error?.message ?? error),
    );

  permissions.request = function (details, callback) {
    let result;
    try {
      result = Promise.resolve(Reflect.apply(request, this, [details]));
    } catch (error) {
      result = undeclared(error) ? Promise.resolve(false) : Promise.reject(error);
    }
    result = result.catch(error => {
      if (undeclared(error)) return false;
      throw error;
    });
    if (typeof callback !== 'function') return result;
    result.then(
      granted => callback(granted),
      error => {
        const runtime = globalThis.chrome?.runtime;
        const descriptor = runtime && Object.getOwnPropertyDescriptor(runtime, 'lastError');
        try {
          if (runtime) {
            Object.defineProperty(runtime, 'lastError', {
              configurable: true,
              value: {message: String(error?.message ?? error)},
            });
          }
          callback();
        } finally {
          if (runtime && descriptor) Object.defineProperty(runtime, 'lastError', descriptor);
          else if (runtime) delete runtime.lastError;
        }
      },
    );
    return undefined;
  };
})();
