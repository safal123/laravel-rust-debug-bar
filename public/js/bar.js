// The collapsed bar along the bottom of the page, and the pill it shrinks to when minimized.

import { flag, statusFlag } from './components.js';
import { h } from './dom.js';
import { formatMs, plural } from './format.js';
import { REQUEST_KINDS } from './history.js';
import { historyMenu } from './history-menu.js';
import { themeControl } from './theme.js';

export function bar(debugbar) {
    const { profile, state } = debugbar;
    const isPanelOpen = Boolean(state.open && profile);

    return h(
        'div',
        { class: 'bar', role: 'toolbar', 'aria-label': 'Debugbar' },
        h(
            'div',
            { class: 'controls' },
            h('button', {
                class: 'control',
                title: state.open ? 'Close the panel' : 'Open the panel',
                'aria-expanded': String(isPanelOpen),
                disabled: !profile,
                text: state.open ? '▾' : '▴',
                onclick: () => debugbar.update({ open: !state.open }),
            }),
            h('button', {
                class: 'control',
                title: 'Minimize',
                text: '–',
                onclick: () => debugbar.update({ minimized: true }),
            }),
        ),
        h('div', { class: 'brand' }, h('span', { class: 'brand-mark', 'aria-hidden': 'true' }), 'Debugbar'),
        // With the panel open these move to its top edge...
        !isPanelOpen && h('div', { class: 'tools' }, historyMenu(debugbar, 'above'), themeControl(debugbar)),
        h(
            'div',
            {
                class: 'stats',
                // The stats scroll sideways when they don't fit; let an ordinary mouse wheel do it...
                onwheel: (event) => {
                    if (event.deltaY && event.currentTarget.classList.contains('overflowing')) {
                        event.preventDefault();
                        event.currentTarget.scrollLeft += event.deltaY;
                    }
                },
            },
            profile ? stats(debugbar) : pending(debugbar),
        ),
    );
}

export function pill(debugbar) {
    const { profile } = debugbar;

    return h(
        'button',
        { class: 'pill', title: 'Show the debugbar', onclick: () => debugbar.update({ minimized: false }) },
        h('span', { class: 'brand-mark', 'aria-hidden': 'true' }),
        profile ? formatMs(profile.duration_ms) : 'Debugbar',
    );
}

function stats(debugbar) {
    const { profile } = debugbar;
    const { summary } = profile;
    const stat = (tab, ...children) =>
        h('button', { class: 'stat', title: `Show ${tab}`, onclick: () => debugbar.openTab(tab) }, ...children);
    const value = (text) => h('span', { class: 'stat-value', text });
    const label = (text) => h('span', { class: 'stat-label', text });

    return [
        stat(
            'request',
            debugbar.current.kind !== 'page' && label(REQUEST_KINDS[debugbar.current.kind]),
            h('span', { class: 'stat-value request-line', text: `${profile.method} ${profile.path}` }),
            statusFlag(profile.status),
        ),
        stat('timeline', value(formatMs(profile.duration_ms))),
        stat(
            'queries',
            value(summary.query_count),
            label(`${plural(summary.query_count, 'query', 'queries')} · ${formatMs(summary.query_ms)}`),
            summary.duplicate_queries > 0 && flag('serious', '▲', `${summary.duplicate_queries} duplicate`),
            summary.slow_queries > 0 && flag('warning', '▲', `${summary.slow_queries} slow`),
        ),
        stat(
            'cache',
            value(summary.cache_hits),
            label(`${plural(summary.cache_hits, 'hit', 'hits')} ·`),
            value(summary.cache_misses),
            label(plural(summary.cache_misses, 'miss', 'misses')),
        ),
        stat(
            'logs',
            value(summary.logs),
            label(plural(summary.logs, 'log', 'logs')),
            summary.errors > 0 &&
                flag('critical', '✕', `${summary.errors} ${plural(summary.errors, 'error', 'errors')}`),
        ),
        ...[
            ['http', summary.http_calls, 'HTTP call', 'HTTP calls'],
            ['mail', summary.mails, 'mail', 'mails'],
            ['jobs', summary.jobs, 'job', 'jobs'],
        ]
            .filter(([, count]) => count > 0)
            .map(([tab, count, one, many]) => stat(tab, value(count), label(plural(count, one, many)))),
    ];
}

function pending({ current, error }) {
    return h(
        'span',
        { class: 'stat' },
        current && h('span', { class: 'stat-value request-line', text: `${current.method} ${current.path}` }),
        h('span', { class: 'muted', text: error ?? 'Loading…' }),
    );
}
