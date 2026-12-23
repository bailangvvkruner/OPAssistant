(function () {
  var bridge = typeof window !== 'undefined' ? window.AndroidBridge : null;

  // Minimal plus runtime shim used by the source app for external links.
  if (typeof window !== 'undefined') {
    window.plus = window.plus || {};
    window.plus.runtime = window.plus.runtime || {};
    if (!window.plus.runtime.openURL) {
      window.plus.runtime.openURL = function (url) {
        var target = String(url);
        if (bridge && bridge.openUrl) {
          bridge.openUrl(target);
        } else {
          window.open(target, '_blank');
        }
      };
    }
    window.plus.os = window.plus.os || { name: 'Android' };
  }

  if (!bridge || !bridge.request) {
    return;
  }

  // Replace XMLHttpRequest with a bridge-backed implementation so H5 builds can
  // reach the router directly without CORS restrictions and with self-signed
  // HTTPS support. This is the API uni.request() uses on H5.
  var pending = Object.create(null);
  var sequence = 0;
  var listeners = typeof WeakMap !== 'undefined' ? new WeakMap() : null;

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
    this._id = 'x' + (++sequence) + '_' + Date.now();
    pending[this._id] = this;
    this.readyState = 2;
    this._fire('readystatechange');
    this.readyState = 3;
    this._fire('readystatechange');

    var payload = null;
    if (body !== undefined && body !== null) {
      payload = typeof body === 'string' ? body : String(body);
    }
    var timeout = this.timeout && this.timeout > 0 ? Math.floor(this.timeout) : 30000;
    try {
      bridge.request(
        this._id,
        this._method,
        this._url,
        JSON.stringify(this._headers),
        payload,
        timeout
      );
    } catch (e) {
      delete pending[this._id];
      this.readyState = 4;
      this._fire('readystatechange');
      this._fire('error', { type: 'error', target: this });
    }
  };

  NativeXMLHttpRequest.prototype.abort = function () {
    this._aborted = true;
    var id = this._id;
    if (id && pending[id]) {
      delete pending[id];
      if (bridge.abort) {
        try { bridge.abort(id); } catch (e) {}
      }
    }
    this._id = null;
    this.readyState = 0;
    this._fire('abort', { type: 'abort', target: this });
  };

  NativeXMLHttpRequest.prototype._handleResult = function (jsonText) {
    this._id = null;
    var result;
    try {
      result = JSON.parse(jsonText);
    } catch (e) {
      this.readyState = 4;
      this.status = 0;
      this._fire('readystatechange');
      this._fire('error', { type: 'error', target: this });
      return;
    }
    if (result.error) {
      this.readyState = 4;
      this.status = 0;
      this.statusText = '';
      this._fire('readystatechange');
      this._fire('error', { type: 'error', target: this });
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
    this._id = null;
    this.readyState = 4;
    this.status = 0;
    this._fire('readystatechange');
    this._fire('error', { type: 'error', target: this });
  };

  window.__nativeXhrCallback = function (id, jsonText) {
    var xhr = pending[id];
    if (!xhr) return;
    delete pending[id];
    xhr._handleResult(jsonText);
  };

  NativeXMLHttpRequest.UNSENT = 0;
  NativeXMLHttpRequest.OPENED = 1;
  NativeXMLHttpRequest.HEADERS_RECEIVED = 2;
  NativeXMLHttpRequest.LOADING = 3;
  NativeXMLHttpRequest.DONE = 4;

  window.XMLHttpRequest = NativeXMLHttpRequest;
})();
