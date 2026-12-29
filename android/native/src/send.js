// How the shared page scripts reach the app. On the desktop this is an
// intercepted navigation (src-tauri/core/src/outbox.rs). `museAio` is put
// there by Android, on Muse pages only.
(function () {
  var line = window.museAio;
  if (!line || window.__museDeckSignal) return;
  window.__museDeckSignal = function (path) { line.postMessage(String(path)); };

  // Files the page makes itself (blob:). Android only gets their address, so
  // the page hands over the name and the contents, one piece at a time.
  var PIECE = 384 * 1024;
  var blobs = new Map();
  var names = new Map();
  var wanted = new Map();
  var make = URL.createObjectURL;
  var revoke = URL.revokeObjectURL;
  URL.createObjectURL = function (what) {
    var url = make.apply(URL, arguments);
    if (what instanceof Blob) blobs.set(url, what);
    return url;
  };
  // Many pages revoke right after the click, before Android has asked.
  URL.revokeObjectURL = function (url) {
    setTimeout(function () { blobs.delete(url); names.delete(url); }, 30000);
    return revoke.apply(URL, arguments);
  };
  function note(node) {
    if (node && node.href && node.hasAttribute('download')) {
      if (names.size > 50) names.delete(names.keys().next().value);
      names.set(node.href, node.getAttribute('download') || '');
    }
  }
  document.addEventListener('click', function (event) {
    note(event.target && event.target.closest && event.target.closest('a[download]'));
  }, true);
  // Links that never enter the page do not reach the listener above.
  ['click', 'dispatchEvent'].forEach(function (name) {
    var native = HTMLAnchorElement.prototype[name];
    HTMLAnchorElement.prototype[name] = function () {
      note(this);
      return native.apply(this, arguments);
    };
  });

  function say(id, fields) {
    fields.id = id;
    line.postMessage(JSON.stringify(fields));
  }
  async function next(id) {
    var file = wanted.get(id);
    if (!file) return;
    try {
      if (file.at >= file.blob.size) {
        wanted.delete(id);
        say(id, { done: true, size: file.blob.size, type: file.blob.type });
        return;
      }
      var bytes = new Uint8Array(await file.blob.slice(file.at, file.at + PIECE).arrayBuffer());
      file.at += bytes.length;
      var text = '';
      for (var i = 0; i < bytes.length; i += 8192) {
        text += String.fromCharCode.apply(null, bytes.subarray(i, i + 8192));
      }
      say(id, { piece: btoa(text) });
    } catch (e) {
      wanted.delete(id);
      say(id, { failed: true });
    }
  }
  line.addEventListener('message', function (event) { next(String(event.data)); });
  window.__museAioFile = {
    name: function (url) { return names.get(url) || ''; },
    send: async function (id, url) {
      try {
        var blob = blobs.get(url) || await (await fetch(url)).blob();
        wanted.set(id, { blob: blob, at: 0 });
        next(id);
      } catch (e) { say(id, { failed: true }); }
    }
  };
})();
