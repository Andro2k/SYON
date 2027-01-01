(function () {
  'use strict';
  var query = new URLSearchParams(location.search);
  var token = query.get('token') || '';
  var size = parseInt(query.get('size') || '100', 10);
  if (!(size >= 25 && size <= 200)) size = 100;
  var theme = query.get('theme');
  if (['dark', 'light', 'minimal', 'glass'].indexOf(theme) < 0) theme = 'dark';
  document.documentElement.setAttribute('data-theme', theme);
  document.documentElement.style.fontSize = (16 * size / 100) + 'px';

  var EMOTE_HOSTS = ['https://static-cdn.jtvnw.net/', 'https://files.kick.com/',
    'https://yt3.ggpht.com/', 'https://yt4.ggpht.com/'];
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

  // Solo las imágenes de los CDN fijos de Kick, Twitch y YouTube.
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

  // 0:00 → «00:00»; con horas, «1:02:03». Para temporizador y cronómetro.
  function formatDuration(ms) {
    var total = Math.max(0, Math.floor(ms / 1000));
    var hours = Math.floor(total / 3600);
    var minutes = Math.floor((total % 3600) / 60);
    var seconds = total % 60;
    function two(n) { return (n < 10 ? '0' : '') + n; }
    return (hours > 0 ? hours + ':' + two(minutes) : two(minutes)) + ':' + two(seconds);
  }

  // Número entero seguro para mostrar: nunca NaN ni un texto cualquiera.
  function count(value) {
    return typeof value === 'number' && isFinite(value) ? String(Math.max(0, Math.floor(value))) : '0';
  }

  // Pixel art: iconos y cifras dibujados con cuadrados SVG, sin imágenes ni fuentes.
  var SVG_NS = 'http://www.w3.org/2000/svg';
  var ICONS = {
    skull: ['#fff', '.xxxxxx.|xxxxxxxx|xooxxoox|xooxxoox|xxxooxxx|.xxxxxx.|.x.xx.x.|.xxxxxx.'],
    trophy: ['#ffd23f', 'xxxxxxxx|x.xxxx.x|x.xxxx.x|.xxxxxx.|..xxxx..|...xx...|..xxxx..|.xxxxxx.'],
    heart: ['#ff6b81', '.xx.xx.|xxxxxxx|xxxxxxx|.xxxxx.|..xxx..|...x...']
  };
  var DIGITS = {
    '0': 'xxx|x.x|x.x|x.x|xxx', '1': '.x.|xx.|.x.|.x.|xxx', '2': 'xxx|..x|xxx|x..|xxx',
    '3': 'xxx|..x|xxx|..x|xxx', '4': 'x.x|x.x|xxx|..x|..x', '5': 'xxx|x..|xxx|..x|xxx',
    '6': 'xxx|x..|xxx|x.x|xxx', '7': 'xxx|..x|..x|..x|..x', '8': 'xxx|x.x|xxx|x.x|xxx',
    '9': 'xxx|x.x|xxx|..x|xxx'
  };

  // Dibuja las filas de una rejilla (x = relleno) en un SVG de celdas cuadradas de `cell` rem.
  function pixelSvg(parts, color, cell) {
    var width = 0;
    var height = 0;
    var svg = document.createElementNS(SVG_NS, 'svg');
    svg.setAttribute('aria-hidden', 'true');
    svg.style.shapeRendering = 'crispEdges';
    parts.forEach(function (part) {
      var rows = part.rows.split('|');
      rows.forEach(function (row, y) {
        for (var x = 0; x < row.length; x++) {
          if (row.charAt(x) !== 'x') continue;
          var rect = document.createElementNS(SVG_NS, 'rect');
          rect.setAttribute('x', String(width + x));
          rect.setAttribute('y', String(y));
          rect.setAttribute('width', '1');
          rect.setAttribute('height', '1');
          rect.setAttribute('fill', color);
          svg.appendChild(rect);
        }
      });
      width += rows[0].length + 1;
      height = Math.max(height, rows.length);
    });
    width -= 1;
    svg.setAttribute('viewBox', '0 0 ' + width + ' ' + height);
    svg.style.width = (width * cell) + 'rem';
    svg.style.height = (height * cell) + 'rem';
    svg.style.display = 'block';
    return svg;
  }

  function pixelIcon(target, name) {
    var icon = ICONS[name];
    target.textContent = '';
    if (icon) target.appendChild(pixelSvg([{ rows: icon[1] }], icon[0], 0.25));
  }

  // Cifras en pixel art; el texto queda en `aria-label` para los lectores de pantalla.
  function pixelNumber(target, text) {
    var parts = String(text).split('').filter(function (ch) { return DIGITS.hasOwnProperty(ch); })
      .map(function (ch) { return { rows: DIGITS[ch] }; });
    target.textContent = '';
    target.setAttribute('aria-label', String(text));
    if (parts.length) target.appendChild(pixelSvg(parts, '#fff', 0.45));
  }

  // Parámetro numérico de la URL dentro de un intervalo; si no, el valor por defecto.
  function numberParam(name, low, high, fallback) {
    var value = parseFloat(query.get(name));
    return value >= low && value <= high ? value : fallback;
  }

  // Página de un widget: recibe el tema `widgets`, atiende su visibilidad (que el servidor reenvía al
  // reconectar, así que un widget oculto sigue oculto tras recargar) y entrega a `render` sus datos.
  // Luminosidad de un color `#rrggbb`, de 0 a 1, para elegir texto claro u oscuro encima.
  function lightness(hex) {
    var r = parseInt(hex.slice(1, 3), 16);
    var g = parseInt(hex.slice(3, 5), 16);
    var b = parseInt(hex.slice(5, 7), 16);
    return (0.299 * r + 0.587 * g + 0.114 * b) / 255;
  }

  // Estilo y color de los widgets elegidos en la aplicación; ?style= en la dirección manda sobre el estilo.
  function applyLook(look) {
    if (!look || typeof look !== 'object') return;
    var root = document.documentElement;
    if (!query.has('style')) {
      if (look.style === 'dark') root.setAttribute('data-wstyle', 'dark');
      else root.removeAttribute('data-wstyle');
    }
    var accent = safeColor(look.accent);
    if (accent) {
      root.style.setProperty('--accent', accent);
      root.style.setProperty('--on-accent', lightness(accent) > 0.6 ? '#0b0b0b' : '#fff');
    } else {
      root.style.removeProperty('--accent');
      root.style.removeProperty('--on-accent');
    }
  }

  function widget(slug, name, render) {
    var root = document.getElementById('root');
    connect('widgets', function (message) {
      if (message.type !== 'widget') return;
      if (message.widget === 'look') { applyLook(message.data); return; }
      if (message.widget === 'visibility') {
        if (message.data && message.data.widget === slug) {
          root.classList.toggle('hidden', message.data.visible === false);
        }
        return;
      }
      if (name && message.widget === name) render(message.data);
    });
    return root;
  }

  window.Overlay = {
    params: query, token: token, size: size, theme: theme,
    el: el, safeColor: safeColor, emoteSrc: emoteSrc, renderMessage: renderMessage,
    mediaUrl: mediaUrl, connect: connect,
    formatDuration: formatDuration, count: count, numberParam: numberParam, widget: widget,
    pixelIcon: pixelIcon, pixelNumber: pixelNumber
  };
})();
