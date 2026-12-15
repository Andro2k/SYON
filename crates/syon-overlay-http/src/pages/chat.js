(function () {
  'use strict';
  var O = window.Overlay;
  var MAX_LINES = 100;
  var ROLES = { broadcaster: 'HOST', moderator: 'MOD', vip: 'VIP', subscriber: 'SUB' };
  var platforms = (O.params.get('platforms') || 'kick,twitch').split(',')
    .map(function (name) { return name.trim().toLowerCase(); })
    .filter(Boolean);
  var showCommands = O.params.get('commands') === 'show';
  var box = document.getElementById('chat');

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

  function addLine(message) {
    var roles = (Array.isArray(message.roles) ? message.roles : [])
      .filter(function (role) { return ROLES.hasOwnProperty(role); });
    var author = String(message.author || '');
    var card = O.el('div', 'msg' + (roles.length ? ' role-' + roles[0] : ''));
    var color = O.safeColor(message.color);
    if (color && !roles.length) card.style.setProperty('--c', color);

    var avatar = O.el('div', 'avatar', (Array.from(author)[0] || '?').toUpperCase());
    avatar.appendChild(O.el('span', 'plat ' + message.platform, message.platform.charAt(0).toUpperCase()));

    var head = O.el('div', 'head');
    head.appendChild(O.el('span', 'author', author));
    roles.forEach(function (role) { head.appendChild(O.el('span', 'badge', ROLES[role])); });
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
    box.appendChild(card);
    while (box.childNodes.length > MAX_LINES) box.removeChild(box.firstChild);
  }

  function handle(message) {
    if (message.type !== 'chat') return;
    if (platforms.indexOf(message.platform) < 0) return;
    if (message.is_command && !showCommands) return;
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
    setInterval(push, 2500);
  }

  if (O.params.get('demo') === '1') demo();
  else O.connect('chat', handle);
})();
