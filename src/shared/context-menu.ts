// Cancel only the WebView default. Feature-specific menus still receive the event.
window.addEventListener('contextmenu', event => event.preventDefault(), true);
