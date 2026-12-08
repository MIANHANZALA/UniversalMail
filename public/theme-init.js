;(function () {
  var d = document.documentElement;
  var c = 'light';
  var m = 'on';
  var q = function (s) {
    try {
      return window.matchMedia(s).matches;
    } catch (e) {
      return false;
    }
  };
  try {
    var s = localStorage.getItem('lm-mode');
    if (s === 'light' || s === 'dark' || s === 'system') c = s;
    var t = localStorage.getItem('lm-motion');
    if (t === 'on' || t === 'off') m = t;
    else if (q('(prefers-reduced-motion: reduce)')) m = 'off';
  } catch (e) {}
  d.dataset.modeChoice = c;
  d.dataset.mode = c === 'system' ? (q('(prefers-color-scheme: dark)') ? 'dark' : 'light') : c;
  d.dataset.motion = m;
})();
