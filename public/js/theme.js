// The theme follows the system's light or dark setting until the developer picks one.

import { h } from './dom.js';

const THEMES = [
    { id: 'system', label: 'System', icon: '◐' },
    { id: 'light', label: 'Light', icon: '☀' },
    { id: 'dark', label: 'Dark', icon: '☾' },
];

/** A button that steps through System, Light, and Dark. */
export function themeControl(debugbar) {
    const index = Math.max(
        THEMES.findIndex((theme) => theme.id === debugbar.state.theme),
        0,
    );
    const current = THEMES[index];
    const next = THEMES[(index + 1) % THEMES.length];

    return h('button', {
        class: 'control theme',
        title: `Theme: ${current.label}. Switch to ${next.label}.`,
        'aria-label': `Theme: ${current.label}. Switch to ${next.label}.`,
        text: current.icon,
        onclick: () => debugbar.update({ theme: next.id }),
    });
}
