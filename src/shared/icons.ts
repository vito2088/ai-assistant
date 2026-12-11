export function svgIcon(name: 'pin' | 'collapse' | 'minimize' | 'sparkle' | 'close' | 'more' | 'add' | 'expand' | 'list' | 'check' | 'edit' | 'image' | 'branch' | 'refresh' | 'fullscreen' | 'exit-fullscreen' | 'folder' | 'file' | 'globe' | 'code' | 'copy' | 'arrow-up' | 'arrow-left' | 'arrow-right') {
  const paths = {
    folder: '<path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/>',
    file: '<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9Z M14 3v6h6M8 13h8M8 17h5"/>',
    globe: '<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/>',
    code: '<path d="m8 7-5 5 5 5m8-10 5 5-5 5m-2-13-4 16"/>',
    copy: '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 4H6a2 2 0 0 0-2 2v10"/>',
    'arrow-up': '<path d="m6 10 6-6 6 6m-6-6v16"/>',
    'arrow-left': '<path d="m10 6-6 6 6 6m-6-6h16"/>',
    'arrow-right': '<path d="m14 6 6 6-6 6m6-6H4"/>',
    pin: '<path d="M9 3h6l-1 5 3 4v2H7v-2l3-4-1-5Z"/><path d="M12 14v7"/>',
    collapse: '<rect x="3.5" y="3.5" width="17" height="17" rx="3"/><rect x="9" y="9" width="6" height="6" rx="1"/>',
    minimize: '<path d="M5 16h14"/>',
    sparkle: '<path d="M12 2.5 14.5 9.5 21.5 12 14.5 14.5 12 21.5 9.5 14.5 2.5 12 9.5 9.5Z" fill="currentColor" stroke="none"/>',
    close: '<path d="M5 5l14 14M19 5 5 19"/>',
    more: '<circle cx="5" cy="12" r="1.4" fill="currentColor" stroke="none"/><circle cx="12" cy="12" r="1.4" fill="currentColor" stroke="none"/><circle cx="19" cy="12" r="1.4" fill="currentColor" stroke="none"/>',
    add: '<path d="M12 5v14M5 12h14"/>',
    expand: '<rect x="3.5" y="3.5" width="17" height="17" rx="3"/><path d="M8 16l8-8M11 8h5v5"/>',
    fullscreen: '<path d="M9 4H4v5m11-5h5v5M4 15v5h5m11-5v5h-5"/>',
    'exit-fullscreen': '<path d="M4 9h5V4m6 0v5h5M9 20v-5H4m16 0h-5v5"/>',
    list: '<path d="M8 6h12M8 12h12M8 18h12"/><path d="M4 6h.01M4 12h.01M4 18h.01"/>',
    check: '<path d="m5 12 4.5 4.5L19 7"/>',
    edit: '<path d="m4 20 4-1L20 7a2.1 2.1 0 0 0-3-3L5 16l-1 4Zm11-14 3 3M5 16l3 3"/>',
    image: '<rect x="3.5" y="4" width="17" height="16" rx="2.5"/><circle cx="9" cy="9" r="1.5"/><path d="m4 17 4-4 3 3 4-5 5 5"/>',
    branch: '<path d="M6 8v8m12-8c0 5-3 7-8 7H6"/><circle cx="6" cy="5.5" r="2.5"/><circle cx="18" cy="5.5" r="2.5"/><circle cx="6" cy="18.5" r="2.5"/>',
    refresh: '<path d="M20 11a8 8 0 0 0-14-5l-2 2m0-5v5h5m-5 5a8 8 0 0 0 14 5l2-2m-5 0h5v5"/>',
  };
  return `<svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${paths[name]}</svg>`;
}
