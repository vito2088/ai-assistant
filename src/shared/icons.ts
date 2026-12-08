export function svgIcon(name: 'pin' | 'collapse' | 'minimize' | 'sparkle' | 'close' | 'more' | 'add' | 'expand' | 'list' | 'check' | 'edit' | 'image') {
  const paths = {
    pin: '<path d="M9 3h6l-1 5 3 4v2H7v-2l3-4-1-5Z"/><path d="M12 14v7"/>',
    collapse: '<rect x="3.5" y="3.5" width="17" height="17" rx="3"/><rect x="9" y="9" width="6" height="6" rx="1"/>',
    minimize: '<path d="M5 16h14"/>',
    sparkle: '<path d="M12 2.5 14.5 9.5 21.5 12 14.5 14.5 12 21.5 9.5 14.5 2.5 12 9.5 9.5Z" fill="currentColor" stroke="none"/>',
    close: '<path d="M5 5l14 14M19 5 5 19"/>',
    more: '<circle cx="5" cy="12" r="1.4" fill="currentColor" stroke="none"/><circle cx="12" cy="12" r="1.4" fill="currentColor" stroke="none"/><circle cx="19" cy="12" r="1.4" fill="currentColor" stroke="none"/>',
    add: '<path d="M12 5v14M5 12h14"/>',
    expand: '<rect x="3.5" y="3.5" width="17" height="17" rx="3"/><path d="M8 16l8-8M11 8h5v5"/>',
    list: '<path d="M8 6h12M8 12h12M8 18h12"/><path d="M4 6h.01M4 12h.01M4 18h.01"/>',
    check: '<path d="m5 12 4.5 4.5L19 7"/>',
    edit: '<path d="m4 20 4-1L20 7a2.1 2.1 0 0 0-3-3L5 16l-1 4Zm11-14 3 3M5 16l3 3"/>',
    image: '<rect x="3.5" y="4" width="17" height="16" rx="2.5"/><circle cx="9" cy="9" r="1.5"/><path d="m4 17 4-4 3 3 4-5 5 5"/>',
  };
  return `<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths[name]}</svg>`;
}
