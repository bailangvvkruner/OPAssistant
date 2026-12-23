(function () {
  if (typeof window === 'undefined') return;

  function tauriInvoke(command, args) {
    if (window.__TAURI_INTERNALS__ && typeof window.__TAURI_INTERNALS__.invoke === 'function') {
      return window.__TAURI_INTERNALS__.invoke(command, args);
    }
    if (window.__TAURI__ && window.__TAURI__.core && typeof window.__TAURI__.core.invoke === 'function') {
      return window.__TAURI__.core.invoke(command, args);
    }
    return Promise.reject(new Error('Tauri bridge unavailable'));
  }

  function hasTauri() {
    return !!(
      (window.__TAURI_INTERNALS__ && typeof window.__TAURI_INTERNALS__.invoke === 'function') ||
      (window.__TAURI__ && window.__TAURI__.core && typeof window.__TAURI__.core.invoke === 'function')
    );
  }

  // Minimal plus runtime shim used by the source app for external links.
  window.plus = window.plus || {};
  window.plus.runtime = window.plus.runtime || {};
  if (!window.plus.runtime.openURL) {
    window.plus.runtime.openURL = function (url) {
      var target = String(url);
      tauriInvoke('open_url', { url: target }).catch(function () {
        window.open(target, '_blank');
      });
    };
  }
  window.plus.os = window.plus.os || { name: 'Android' };

  if (!hasTauri()) {
    return;
  }

  // Route XMLHttpRequest (used by uni.request on H5) through the Rust backend so
  // requests to routers are not blocked by CORS and invalid HTTPS certificates
  // can be accepted.
  var pending = Object.create(null);
  var sequence = 0;

  function base64ToBytes(base64) {
    var binary = atob(base64 || '');
    var bytes = new Uint8Array(binary.length);
    for (var i = 0; i < binary.length; i++) {
      bytes[i] = binary.charCodeAt(i);
    }
    return bytes;
  }

  function utf8Decode(bytes) {
    if (typeof TextDecoder !== 'undefined') {
      return new TextDecoder('utf-8').decode(bytes);
    }
    var binary = '';
    for (var i = 0; i < bytes.length; i++) {
      binary += String.fromCharCode(bytes[i]);
    }
    try {
      return decodeURIComponent(escape(binary));
    } catch (e) {
      return binary;
    }
  }

  function NativeXMLHttpRequest() {
    this.readyState = 0;
    this.status = 0;
    this.statusText = '';
    this.response = '';
    this.responseText = '';
    this.responseType = '';
    this.responseURL = '';
    this.withCredentials = false;
    this.timeout = 0;
    this.onload = null;
    this.onerror = null;
    this.onabort = null;
    this.ontimeout = null;
    this.onreadystatechange = null;
    this._method = 'GET';
    this._url = '';
    this._headers = {};
    this._responseHeaders = '';
    this._id = null;
    this._aborted = false;
    this._listeners = {};
  }

  NativeXMLHttpRequest.prototype.addEventListener = function (type, listener) {
    if (typeof listener !== 'function') return;
    if (!this._listeners[type]) this._listeners[type] = [];
    this._listeners[type].push(listener);
  };

  NativeXMLHttpRequest.prototype.removeEventListener = function (type, listener) {
    var list = this._listeners[type];
    if (!list) return;
    var index = list.indexOf(listener);
    if (index >= 0) list.splice(index, 1);
  };

  NativeXMLHttpRequest.prototype._fire = function (type, event) {
    var handler = this['on' + type];
    if (typeof handler === 'function') {
      try {
        handler.call(this, event || { type: type, target: this });
      } catch (e) {
        setTimeout(function () { throw e; }, 0);
      }
    }
    var list = this._listeners[type];
    if (list) {
      list.slice().forEach(function (listener) {
        try {
          listener.call(this, event || { type: type, target: this });
        } catch (e) {
          setTimeout(function () { throw e; }, 0);
        }
      }, this);
    }
  };

  NativeXMLHttpRequest.prototype.open = function (method, url, async) {
    this._method = String(method || 'GET').toUpperCase();
    this._url = String(url);
    this._async = async !== false;
    this._headers = {};
    this._aborted = false;
    this._id = null;
    this.status = 0;
    this.statusText = '';
    this.response = '';
    this.responseText = '';
    this.readyState = 1;
    this._fire('readystatechange');
  };

  NativeXMLHttpRequest.prototype.setRequestHeader = function (name, value) {
    var key = String(name);
    var existingKey = null;
    for (var k in this._headers) {
      if (Object.prototype.hasOwnProperty.call(this._headers, k) && k.toLowerCase() === key.toLowerCase()) {
        existingKey = k;
        break;
      }
    }
    if (existingKey) {
      this._headers[existingKey] += ', ' + String(value);
    } else {
      this._headers[key] = String(value);
    }
  };

  NativeXMLHttpRequest.prototype.getResponseHeader = function (name) {
    var lower = String(name).toLowerCase();
    var lines = this._responseHeaders.split('\n');
    for (var i = 0; i < lines.length; i++) {
      var index = lines[i].indexOf(':');
      if (index > 0 && lines[i].slice(0, index).trim().toLowerCase() === lower) {
        return lines[i].slice(index + 1).trim();
      }
    }
    return null;
  };

  NativeXMLHttpRequest.prototype.getAllResponseHeaders = function () {
    return this._responseHeaders;
  };

  NativeXMLHttpRequest.prototype.overrideMimeType = function () {};

  NativeXMLHttpRequest.prototype.send = function (body) {
    var self = this;
    if (this.readyState !== 1) {
      throw new Error('InvalidStateError: XMLHttpRequest is not opened');
    }
    if (this._aborted) return;
    var id = 'x' + (++sequence) + '_' + Date.now();
    this._id = id;
    pending[id] = this;
    this.readyState = 2;
    this._fire('readystatechange');
    this.readyState = 3;
    this._fire('readystatechange');

    var payload = null;
    if (body !== undefined && body !== null) {
      payload = typeof body === 'string' ? body : String(body);
    }
    var timeout = this.timeout && this.timeout > 0 ? Math.floor(this.timeout) : 30000;
    tauriInvoke('http_request', {
      method: this._method,
      url: this._url,
      headers: this._headers,
      body: payload,
      timeout: timeout
    }).then(function (result) {
      if (self._id !== id) return;
      delete pending[id];
      self._id = null;
      self._handleResult(result);
    }, function () {
      if (self._id !== id) return;
      delete pending[id];
      self._id = null;
      self._handleError();
    });
  };

  NativeXMLHttpRequest.prototype.abort = function () {
    this._aborted = true;
    if (this._id && pending[this._id]) {
      delete pending[this._id];
    }
    this._id = null;
    this.readyState = 0;
    this._fire('abort', { type: 'abort', target: this });
  };

  NativeXMLHttpRequest.prototype._handleResult = function (result) {
    if (!result || result.error) {
      this._handleError();
      return;
    }
    this.status = result.status || 0;
    this.statusText = result.statusText || '';
    this._responseHeaders = result.headers || '';
    var bytes = base64ToBytes(result.body || '');
    var type = this.responseType || '';
    if (type === 'arraybuffer') {
      this.response = bytes.buffer;
    } else {
      var text = utf8Decode(bytes);
      this.responseText = text;
      if (type === 'json') {
        try {
          this.response = JSON.parse(text);
        } catch (e) {
          this.response = null;
        }
      } else {
        this.response = text;
      }
    }
    this.readyState = 4;
    this._fire('readystatechange');
    this._fire('load', { type: 'load', target: this });
  };

  NativeXMLHttpRequest.prototype._handleError = function () {
    this.readyState = 4;
    this.status = 0;
    this._fire('readystatechange');
    this._fire('error', { type: 'error', target: this });
  };

  NativeXMLHttpRequest.UNSENT = 0;
  NativeXMLHttpRequest.OPENED = 1;
  NativeXMLHttpRequest.HEADERS_RECEIVED = 2;
  NativeXMLHttpRequest.LOADING = 3;
  NativeXMLHttpRequest.DONE = 4;

  window.XMLHttpRequest = NativeXMLHttpRequest;
})();
