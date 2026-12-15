(function () {
  'use strict';
  var O = window.Overlay;
  var LAYOUTS = ['wide', 'square', 'compact', 'bar'];
  var now = document.getElementById('now');
  var bg = document.getElementById('bg');
  var cover = document.getElementById('cover');
  var thumb = document.getElementById('thumb');
  var title = document.getElementById('title');
  var artist = document.getElementById('artist');
  var by = document.getElementById('by');
  var fill = document.getElementById('fill');
  var state = document.getElementById('state');
  var urlLayout = O.params.has('layout');
  var layout = LAYOUTS.indexOf(O.params.get('layout')) < 0 ? 'wide' : O.params.get('layout');
  // Posición en la pantalla: vertical (t, m, b) y horizontal (l, c, r); por defecto, arriba a la izquierda.
  var pos = /^[tmb][lcr]$/.test(O.params.get('pos') || '') ? O.params.get('pos') : 'tl';
  document.body.dataset.v = pos.charAt(0);
  document.body.dataset.h = pos.charAt(1);
  var track = null;
  var receivedAt = 0;
  var shown = '';

  function progress() {
    if (!track || !(track.duration_ms > 0)) { fill.style.width = '0%'; return; }
    // La posición viene con el mensaje; desde entonces avanza con el reloj de la página, salvo en pausa.
    var elapsed = track.paused === true ? 0 : Date.now() - receivedAt;
    var position = Math.min(track.duration_ms, track.position_ms + elapsed);
    fill.style.width = (100 * position / track.duration_ms) + '%';
  }

  function picture(url) {
    var ok = url.indexOf('https://') === 0 || url.indexOf('data:image/') === 0;
    function hide() { cover.classList.add('hidden'); bg.classList.add('hidden'); }
    if (!ok) { thumb.removeAttribute('src'); bg.removeAttribute('src'); hide(); return; }
    thumb.src = url;
    bg.src = url;
    thumb.onerror = hide;
    cover.classList.toggle('zoom', url.indexOf('ytimg.com') >= 0);
    cover.classList.remove('hidden');
    bg.classList.remove('hidden');
  }

  function show(playing) {
    if (!playing) {
      track = null;
      shown = '';
      now.classList.add('hidden');
      return;
    }
    track = playing;
    receivedAt = Date.now();
    title.textContent = String(playing.title || '');
    artist.textContent = String(playing.artist || '');
    if (typeof playing.requester === 'string' && playing.requester !== '') {
      by.textContent = 'pedida por ' + playing.requester;
      by.classList.remove('hidden');
    } else {
      by.textContent = '';
      by.classList.add('hidden');
    }
    picture(typeof playing.thumbnail === 'string' ? playing.thumbnail : '');
    state.textContent = playing.paused === true ? '❚❚' : '▶';
    now.className = layout;
    // La animación de entrada se repite solo cuando cambia la canción.
    var id = title.textContent + '\n' + artist.textContent;
    if (id !== shown) {
      shown = id;
      now.style.animation = 'none';
      void now.offsetWidth;
      now.style.animation = '';
    }
    progress();
  }

  setInterval(progress, 250);
  if (O.params.get('demo') === '1') {
    show({ title: 'Noche lenta', artist: 'Casa de Cobre', requester: 'Mila', duration_ms: 200000, position_ms: 30000, paused: false });
  } else {
    O.connect('music', function (message) {
      if (message.type === 'music_config') {
        // La dirección de la página manda sobre el ajuste de la aplicación.
        if (!urlLayout && LAYOUTS.indexOf(message.layout) >= 0) {
          layout = message.layout;
          if (track) now.className = layout;
        }
        return;
      }
      if (message.type !== 'music') return;
      show(message.now_playing);
    });
  }
})();
