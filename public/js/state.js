// What the developer last chose (panel open, tab, height), remembered across page loads.

const STORAGE_KEY = 'laravel-debugbar';
const MIN_PANEL_HEIGHT = 140;

export const BAR_HEIGHT = 32;

export function loadState() {
    const defaults = { open: false, minimized: false, tab: 'timeline', height: 320, theme: 'system' };

    try {
        return { ...defaults, ...JSON.parse(localStorage.getItem(STORAGE_KEY) ?? '{}') };
    } catch {
        return defaults;
    }
}

export function saveState(state) {
    try {
        localStorage.setItem(STORAGE_KEY, JSON.stringify(state));
    } catch {
        // Storage can be unavailable, such as in some private windows; the bar still works without it...
    }
}

export function clampHeight(height) {
    return Math.min(Math.max(height, MIN_PANEL_HEIGHT), Math.round(window.innerHeight * 0.85));
}
