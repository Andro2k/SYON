(function () {
  'use strict';
  var O = window.Overlay;
  // Solo el chat: sin ?theme= se dibuja con glass.
  if (!O.params.has('theme')) document.documentElement.setAttribute('data-theme', 'glass');
  var MAX_LINES = 100;
  var ROLES = { broadcaster: 'HOST', moderator: 'MOD', vip: 'VIP', subscriber: 'SUB' };
  // Insignia propia de cada plataforma; el rol que no tenga imagen se muestra como texto.
  var BADGES = {
    twitch: {
      // Las globales de Twitch; la insignia propia de suscriptor del canal exige su API.
      broadcaster: 'https://static-cdn.jtvnw.net/badges/v1/5527c58c-fb7d-422d-b71b-f309dcb85cc1/2',
      subscriber: 'https://static-cdn.jtvnw.net/badges/v1/5d9f2208-5dd8-11e7-8513-2ff4adfae661/2',
      moderator: 'twitch_mod.png',
      vip: 'twitch_vip.png'
    },
    kick: { moderator: 'kick_mod.svg', vip: 'kick_vip.svg' },
    youtube: { broadcaster: 'youtube_owner.svg', moderator: 'youtube_mod.svg', subscriber: 'youtube_member.svg' }
  };
  var MARKS = { twitch: 'twitch_icon.png', kick: 'kick_icon.png', youtube: 'youtube_icon.svg' };
  var platforms = (O.params.get('platforms') || 'kick,twitch,youtube').split(',')
    .map(function (name) { return name.trim().toLowerCase(); })
    .filter(Boolean);
  var showCommands = O.params.get('commands') === 'show';
  var box = document.getElementById('chat');
  // La dirección de la página manda sobre los ajustes de la aplicación.
  var urlPlatforms = O.params.has('platforms');
  var urlCommands = O.params.has('commands');
  var duration = 0;
  var showAlerts = true;
  var avatars = new Map();
  var hidden = new Map();

  // Resalta las menciones solo en los nodos de texto; los emotes no se tocan.
  function highlightMentions(body) {
    Array.prototype.slice.call(body.childNodes).forEach(function (node) {
      if (node.nodeType !== 3) return;
      var parts = node.textContent.split(/(@[A-Za-z0-9_]+)/);
      if (parts.length < 2) return;
      parts.forEach(function (part, index) {
        body.insertBefore(index % 2 ? O.el('strong', '', part) : document.createTextNode(part), node);
      });
      body.removeChild(node);
    });
  }

  function onlyEmotes(body) {
    return !!body.querySelector('.emote') && body.textContent.trim() === '';
  }

  // Si la imagen no carga, queda el texto en su lugar.
  function badgeImage(file, className, label) {
    var image = O.el('img', className);
    image.src = file.indexOf('https:') === 0
      ? file
      : '/badges/' + file + '?token=' + encodeURIComponent(O.params.get('token') || '');
    image.alt = label;
    image.title = label;
    image.onerror = function () { image.replaceWith(O.el('span', className, label)); };
    return image;
  }

  function addLine(message) {
    var roles = (Array.isArray(message.roles) ? message.roles : [])
      .filter(function (role) { return ROLES.hasOwnProperty(role); });
    var author = String(message.author || '');
    var card = O.el('div', 'msg' + (roles.length ? ' role-' + roles[0] : ''));
    var color = O.safeColor(message.color);
    if (color && !roles.length) card.style.setProperty('--c', color);

    var avatar = O.el('div', 'avatar', (Array.from(author)[0] || '?').toUpperCase());
    avatar.dataset.user = message.platform + ':' + message.author_id;
    paintAvatar(avatar, avatars.get(avatar.dataset.user));
    var mark = MARKS[message.platform];
    if (mark) avatar.appendChild(badgeImage(mark, 'plat ' + message.platform, message.platform.charAt(0).toUpperCase()));

    var head = O.el('div', 'head');
    var images = BADGES[message.platform] || {};
    roles.forEach(function (role) {
      if (images[role]) head.appendChild(badgeImage(images[role], 'badge', ROLES[role]));
    });
    head.appendChild(O.el('span', 'author', author));
    roles.forEach(function (role) {
      if (!images[role]) head.appendChild(O.el('span', 'badge', ROLES[role]));
    });
    // El mensaje no trae hora: se usa la de llegada a la página.
    head.appendChild(O.el('span', 'time', new Date().toTimeString().slice(0, 5)));

    var body = O.el('div');
    body.appendChild(O.renderMessage(message.text, message.emotes));
    if (onlyEmotes(body)) body.className = 'big';
    else highlightMentions(body);

    var content = O.el('div', 'content');
    content.appendChild(head);
    content.appendChild(body);
    card.appendChild(avatar);
    card.appendChild(content);
    card.dataset.id = message.id || '';
    card.dataset.platform = message.platform;
    card.dataset.author = author.toLowerCase();
    box.appendChild(card);
    if (duration) setTimeout(function () { card.remove(); }, duration * 1000);
    while (box.childNodes.length > MAX_LINES) box.removeChild(box.firstChild);
  }

  // Sin foto, o si no carga, queda la inicial.
  function paintAvatar(node, url) {
    var src = O.emoteSrc(url);
    if (!src || node.querySelector('img:not(.plat)')) return;
    var image = O.el('img');
    image.src = src;
    image.alt = '';
    image.onerror = function () { image.remove(); };
    node.appendChild(image);
  }

  function setAvatar(message) {
    var key = message.platform + ':' + message.author_id;
    avatars.set(key, message.url);
    if (avatars.size > 500) avatars.delete(avatars.keys().next().value);
    box.querySelectorAll('.avatar').forEach(function (node) {
      if (node.dataset.user === key) paintAvatar(node, message.url);
    });
  }

  function cardOf(id) {
    return Array.from(box.children).find(function (card) { return card.dataset.id === id; });
  }

  function addGif(message) {
    var src = O.mediaUrl(message.media);
    if (!src) return;
    // Con los comandos ocultos, el mensaje se muestra solo cuando llega su GIF.
    var waiting = hidden.get(message.id);
    if (waiting) { hidden.delete(message.id); addLine(waiting); }
    var card = cardOf(message.id);
    if (!card) return;
    var image = O.el('img', 'gif');
    image.src = src;
    image.alt = 'GIF';
    card.querySelector('.content').appendChild(image);
  }

  // Quita de la pantalla, y de los que esperan su GIF, lo que la moderación retiró.
  function removeWhere(platform, matches) {
    Array.from(box.children).forEach(function (card) {
      if (card.dataset.platform === platform && matches(card.dataset.id, card.dataset.author)) card.remove();
    });
    hidden.forEach(function (message, id) {
      if (message.platform === platform && matches(id, String(message.author || '').toLowerCase())) hidden.delete(id);
    });
  }

  function addNotice(message) {
    if (!showAlerts || platforms.indexOf(message.platform) < 0) return;
    var count = Number(message.count) || 1;
    var text = message.gift
      ? (count === 1 ? ' regaló una suscripción' : ' regaló ' + count + ' suscripciones')
      : (count > 1 ? ' renovó su suscripción x' + count : ' se suscribió');
    var card = O.el('div', 'msg notice');
    var content = O.el('div', 'content');
    content.appendChild(O.el('strong', 'author', String(message.author || '')));
    content.appendChild(document.createTextNode(text));
    card.appendChild(O.el('div', 'avatar', message.gift ? '🎁' : '♥'));
    card.appendChild(content);
    box.appendChild(card);
    while (box.childNodes.length > MAX_LINES) box.removeChild(box.firstChild);
    if (duration) setTimeout(function () { card.remove(); }, duration * 1000);
  }

  function configure(config) {
    if (!urlPlatforms && Array.isArray(config.platforms)) platforms = config.platforms;
    if (!urlCommands) showCommands = config.commands === true;
    box.classList.toggle('noroles', config.roles === false);
    box.classList.toggle('noplat', config.platform === false);
    box.classList.toggle('notime', config.time === false);
    box.classList.toggle('down', config.flow === 'down');
    box.classList.toggle('row', config.flow === 'row');
    showAlerts = config.alerts !== false;
    duration = config.duration > 0 ? config.duration : 0;
  }

  function handle(message) {
    if (message.type === 'config') return configure(message);
    if (message.type === 'avatar') return setAvatar(message);
    if (message.type === 'gif') return addGif(message);
    if (message.type === 'notice') return addNotice(message);
    if (message.type === 'delete') {
      return removeWhere(message.platform, function (id) { return id === message.id; });
    }
    if (message.type === 'ban') {
      var banned = String(message.author || '').toLowerCase();
      return removeWhere(message.platform, function (id, author) { return author === banned; });
    }
    if (message.type !== 'chat') return;
    if (platforms.indexOf(message.platform) < 0) return;
    if (message.is_command && !showCommands) {
      if (message.id) hidden.set(message.id, message);
      if (hidden.size > 20) hidden.delete(hidden.keys().next().value);
      return;
    }
    addLine(message);
  }

  function demo() {
    var samples = [
      ['twitch', 'Streamer_name', ['broadcaster'], 'Este es un mensaje de prueba'],
      ['twitch', 'Milaeshop', [], 'Un mensaje largo, largo, largo, para ver cómo se acomoda en dos líneas'],
      ['kick', 'Vip User', ['vip'], 'Este es un mensaje de un VIP'],
      ['twitch', 'Moderator', ['moderator'], '!uptime'],
      ['kick', 'Subscriber', ['subscriber'], 'hola @Moderator, soy sub']
    ];
    var next = 0;
    function push() {
      var s = samples[next++ % samples.length];
      handle({ type: 'chat', platform: s[0], author: s[1], roles: s[2], text: s[3], is_command: s[3].charAt(0) === '!' });
    }
    samples.forEach(push);
    handle({ type: 'notice', platform: 'twitch', author: 'Fernando', gift: false, count: 10 });
    setInterval(push, 2500);
  }

  if (O.params.get('demo') === '1') demo();
  else O.connect('chat', handle);
})();
