(function () {
  'use strict';
  var query = new URLSearchParams(location.search);
  var token = query.get('token') || '';
  var size = parseInt(query.get('size') || '100', 10);
  if (!(size >= 25 && size <= 200)) size = 100;
  var theme = query.get('theme');
  if (['dark', 'light', 'minimal'].indexOf(theme) < 0) theme = 'dark';
  document.documentElement.setAttribute('data-theme', theme);
  document.documentElement.style.fontSize = (16 * size / 100) + 'px';

  var EMOTE_HOSTS = ['https://static-cdn.jtvnw.net/', 'https://files.kick.com/'];
  var encoder = new TextEncoder();
  var decoder = new TextDecoder();

  // Nodo de texto seguro: nada de lo que escribe un espectador se interpreta como HTML.
  function el(tag, className, text) {
    var node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined && text !== null) node.textContent = String(text);
    return node;
  }

  function safeColor(value) {
    return typeof value === 'string' && /^#[0-9a-fA-F]{6}$/.test(value) ? value : null;
  }

  // Solo las imágenes de los CDN fijos de Kick y de Twitch.
  function emoteSrc(url) {
    if (typeof url !== 'string') return null;
    for (var i = 0; i < EMOTE_HOSTS.length; i++) {
      if (url.indexOf(EMOTE_HOSTS[i]) === 0) return url;
    }
    return null;
  }

  // Los desplazamientos de los emotes son bytes UTF-8, no caracteres de JavaScript.
  function renderMessage(text, emotes) {
    var bytes = encoder.encode(String(text));
    var fragment = document.createDocumentFragment();
    var list = (Array.isArray(emotes) ? emotes : []).slice().sort(function (a, b) { return a.start - b.start; });
    var cursor = 0;
    function plain(from, to) {
      if (to > from) fragment.appendChild(document.createTextNode(decoder.decode(bytes.subarray(from, to))));
    }
    list.forEach(function (emote) {
      if (!(emote.start >= cursor && emote.end > emote.start && emote.end <= bytes.length)) return;
      plain(cursor, emote.start);
      var src = emoteSrc(emote.url);
      if (src) {
        var img = el('img', 'emote');
        img.src = src;
        img.alt = String(emote.text || '');
        fragment.appendChild(img);
      } else {
        fragment.appendChild(document.createTextNode(String(emote.text || '')));
      }
      cursor = emote.end;
    });
    plain(cursor, bytes.length);
    return fragment;
  }

  function mediaUrl(path) {
    if (typeof path !== 'string' || path.indexOf('/media/') !== 0) return null;
    return path + '?token=' + encodeURIComponent(token);
  }

  // Un WebSocket por tema. Al reconectar el servidor vuelve a mandar el último estado.
  function connect(topic, handler) {
    var delay = 1000;
    function open() {
      var scheme = location.protocol === 'https:' ? 'wss:' : 'ws:';
      var socket = new WebSocket(scheme + '//' + location.host + '/ws?topic=' + encodeURIComponent(topic) + '&token=' + encodeURIComponent(token));
      socket.onopen = function () { delay = 1000; };
      socket.onmessage = function (event) {
        var message;
        try { message = JSON.parse(event.data); } catch (_) { return; }
        if (message && typeof message === 'object') handler(message);
      };
      socket.onclose = function () {
        setTimeout(open, delay);
        delay = Math.min(delay * 2, 10000);
      };
      socket.onerror = function () { try { socket.close(); } catch (_) { /* ya cerrado */ } };
    }
    open();
  }

  window.Overlay = {
    params: query, token: token, size: size, theme: theme,
    el: el, safeColor: safeColor, emoteSrc: emoteSrc, renderMessage: renderMessage,
    mediaUrl: mediaUrl, connect: connect
  };
})();
