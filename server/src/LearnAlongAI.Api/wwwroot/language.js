// The language of the site's pages: the one chosen here before, else the
// browser's. Runs in the head, so the other one never shows.
(() => {
  const KEY = 'learnalongai-language';
  const root = document.documentElement;
  let kept;
  try { kept = localStorage.getItem(KEY); } catch { /* not allowed: only for this page then */ }
  root.lang = ['tr', 'en'].includes(kept) ? kept : navigator.language.startsWith('tr') ? 'tr' : 'en';

  const label = (button) => {
    const turkish = root.lang === 'tr';
    // Beside the button's sign.
    button.lastElementChild.textContent = turkish ? 'English' : 'Türkçe';
    button.lang = turkish ? 'en' : 'tr';
  };
  document.addEventListener('DOMContentLoaded', () => {
    const button = document.getElementById('language');
    if (!button) return;
    label(button);
    button.addEventListener('click', () => {
      root.lang = root.lang === 'tr' ? 'en' : 'tr';
      try { localStorage.setItem(KEY, root.lang); } catch { /* as above */ }
      label(button);
      document.dispatchEvent(new Event('language'));
    });
  });
})();
