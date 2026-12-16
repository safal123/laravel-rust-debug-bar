// The request history: a button in the bar and the list it opens of every request this page made.

import { statusFlag } from './components.js';
import { h } from './dom.js';
import { formatMs, plural } from './format.js';
import { REQUEST_KINDS } from './history.js';

/** `placement` is where the list opens: 'above' the bar, or 'below' the panel's tab row. */
export function historyMenu(debugbar, placement) {
    const { requests, historyOpen, following } = debugbar;

    return h(
        'div',
        {
            class: 'history',
            onkeydown: (event) => {
                if (event.key === 'Escape' && historyOpen) {
                    event.stopPropagation();
                    debugbar.historyOpen = false;
                    debugbar.render();
                }
            },
        },
        h(
            'button',
            {
                class: 'stat history-toggle',
                title: 'Requests this page made',
                'aria-haspopup': 'true',
                'aria-expanded': String(historyOpen),
                onclick: () => {
                    debugbar.historyOpen = !historyOpen;
                    debugbar.render();
                },
            },
            h('span', { class: 'stat-value', text: requests.length }),
            h('span', { class: 'stat-label', text: plural(requests.length, 'request', 'requests') }),
            !following && h('span', { class: 'flag muted', 'data-icon': '❙❙', text: 'Paused' }),
            h('span', { class: 'caret', 'aria-hidden': 'true', text: '▾' }),
        ),
        historyOpen && list(debugbar, placement),
    );
}

function list(debugbar, placement) {
    const { requests, current, following } = debugbar;

    return h(
        'div',
        { class: `history-menu ${placement}`, role: 'dialog', 'aria-label': 'Request history' },
        h(
            'div',
            { class: 'history-header' },
            h('span', {
                class: 'muted',
                text: following ? 'Showing each new request as it arrives' : 'Showing an earlier request',
            }),
            !following && h('button', { class: 'link', text: 'Follow the latest', onclick: () => debugbar.follow() }),
        ),
        h(
            'ol',
            { class: 'history-list' },
            ...requests.map((request) =>
                h(
                    'li',
                    {},
                    h(
                        'button',
                        {
                            class: 'history-item',
                            'aria-current': request === current ? 'true' : null,
                            onclick: () => debugbar.select(request),
                        },
                        h('span', { class: 'history-kind muted', text: REQUEST_KINDS[request.kind] }),
                        h('span', {
                            class: 'history-path',
                            text: `${request.profile?.method ?? request.method} ${request.profile?.path ?? request.path}`,
                        }),
                        statusFlag(request.profile?.status ?? request.status),
                        h('span', {
                            class: 'history-time number muted',
                            text: request.profile ? formatMs(request.profile.duration_ms) : request.error ? '—' : '…',
                            title: request.at.toLocaleTimeString(),
                        }),
                    ),
                ),
            ),
        ),
    );
}
