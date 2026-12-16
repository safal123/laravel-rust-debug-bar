// The controller: mounts the debugbar, holds its state and request history, and re-renders.

import { fetchProfile } from './api.js';
import { bar, pill } from './bar.js';
import { h } from './dom.js';
import { pageRequest, redirectRequest, watchRequests } from './history.js';
import { panel } from './panel.js';
import { BAR_HEIGHT, loadState, saveState } from './state.js';

const MAX_HISTORY = 50;

export function mount({ requestId, redirectedFrom, endpoint, stylesheet, ignore = '' }) {
    const host = h('div', { id: 'laravel-debugbar' });
    const root = host.attachShadow({ mode: 'open' });
    const container = h('div', { class: 'debugbar' });

    root.append(h('link', { rel: 'stylesheet', href: stylesheet }), container);
    document.body.append(host);

    const debugbar = createDebugbar(container, endpoint);
    const ignoredPaths = ignore.split(',').filter(Boolean);

    void debugbar.track(pageRequest(requestId, redirectedFrom));
    watchRequests(ignoredPaths, (request) => debugbar.track(request));
    document.addEventListener('inertia:navigate', (event) => {
        const { url } = event.detail.page;

        // Inertia can announce the page before the request's load event reaches the history...
        setTimeout(() => debugbar.navigated(url));
    });
    closeMenusFromOutside(debugbar);
}

/**
 * The object every view receives: the request on show and its profile, the history, the
 * remembered state, and the actions views call instead of importing this module back.
 */
function createDebugbar(container, endpoint) {
    const bodyPadding = parseFloat(getComputedStyle(document.body).paddingBottom) || 0;
    let shown = null;

    const debugbar = {
        endpoint,
        state: loadState(),
        /** Newest first. */
        requests: [],
        current: null,
        /** Whether the debugbar switches to each new request as it arrives. */
        following: true,
        historyOpen: false,

        get profile() {
            return debugbar.current?.profile ?? null;
        },

        get error() {
            return debugbar.current?.error ?? null;
        },

        render() {
            const scroll = container.querySelector('.content')?.scrollTop ?? 0;
            const showing = `${debugbar.current?.id}:${debugbar.profile ? debugbar.state.tab : 'loading'}`;

            container.dataset.theme = debugbar.state.theme;

            if (debugbar.state.minimized) {
                container.replaceChildren(pill(debugbar));
                document.body.style.paddingBottom = `${bodyPadding}px`;
            } else {
                const isPanelOpen = debugbar.state.open && debugbar.profile;

                container.replaceChildren(...(isPanelOpen ? [panel(debugbar)] : []), bar(debugbar));
                document.body.style.paddingBottom = `${bodyPadding + BAR_HEIGHT}px`;
            }

            const stats = container.querySelector('.stats');
            stats?.classList.toggle('overflowing', stats.scrollWidth > stats.clientWidth);

            // A new request arriving re-renders the bar; whoever is reading the panel keeps their place...
            const content = container.querySelector('.content');
            if (content && showing === shown) {
                content.scrollTop = scroll;
            }
            shown = showing;
        },

        update(changes) {
            Object.assign(debugbar.state, changes);
            debugbar.remember();
            debugbar.render();
        },

        /** Open `tab`, or close the panel when `tab` is already showing. */
        openTab(tab) {
            const isShowing = debugbar.state.open && debugbar.state.tab === tab;

            debugbar.update({ open: !isShowing, tab });
        },

        remember() {
            saveState(debugbar.state);
        },

        /** Add a request to the history, and show it when following the latest one. */
        async track(request) {
            if (request.kind === 'prefetch' && request.path === awaitingPrefetch) {
                awaitingPrefetch = null;
                request.kind = 'inertia';
                request.prefetched = true;
            }

            addRedirects(request);
            debugbar.requests.unshift(request);
            debugbar.requests.splice(MAX_HISTORY);

            // Prefetches are pages the visitor may never open, so they wait in the history...
            if (debugbar.current && (!debugbar.following || request.kind === 'prefetch')) {
                debugbar.render();
                await load(request);
                debugbar.render();
                return;
            }

            if (!debugbar.current) {
                debugbar.current = request;
                debugbar.render();
            }

            // Load before switching, so following doesn't flash "Loading…" on every visit.
            await load(request);
            if (debugbar.following && latest() === request) {
                debugbar.current = request;
            }
            debugbar.render();
        },

        /** Show a request picked from the history. Picking an earlier one stops following. */
        async select(request) {
            debugbar.current = request;
            debugbar.following = request === latest();
            debugbar.historyOpen = false;
            debugbar.render();

            await load(request);
            debugbar.render();
        },

        follow() {
            const request = latest();

            if (request) {
                void debugbar.select(request);
            }
        },

        /**
         * Inertia showed the page at `url`. A page it already had (prefetched, or reached with the
         * back button) is shown without a request of its own, so the request that fetched it is
         * the one to show.
         */
        navigated(url) {
            const target = new URL(url, location.href);
            const path = target.pathname + target.search;
            const request = debugbar.requests.find((known) => known.kind !== 'redirect' && known.path === path);

            awaitingPrefetch = null;
            if (!request) {
                // Clicked while the prefetch is still on its way: it becomes the visit when it lands.
                awaitingPrefetch = path;
                return;
            }

            if (request === latest()) {
                return;
            }

            debugbar.requests.splice(debugbar.requests.indexOf(request), 1);
            if (request.kind === 'prefetch') {
                request.kind = 'inertia';
                request.prefetched = true;
            }
            void debugbar.track(request);
        },
    };

    let awaitingPrefetch = null;

    function latest() {
        return debugbar.requests.find((request) => request.kind !== 'prefetch' && request.kind !== 'redirect');
    }

    // A form submission answers with a redirect, so it reaches the page only through the request after it...
    function addRedirects(request) {
        for (const id of request.redirectedFrom) {
            if (debugbar.requests.some((known) => known.id === id)) {
                continue;
            }

            const redirect = redirectRequest(id);
            debugbar.requests.unshift(redirect);
            void load(redirect).then(() => debugbar.render());
        }
    }

    function load(request) {
        request.loading ??= fetchProfile(endpoint, request.id).then(
            (profile) => {
                request.profile = profile;
            },
            (error) => {
                request.error = error.message;
            },
        );

        return request.loading;
    }

    return debugbar;
}

function closeMenusFromOutside(debugbar) {
    document.addEventListener('pointerdown', (event) => {
        const inside = event.composedPath().some((element) => element.classList?.contains('history'));

        if (debugbar.historyOpen && !inside) {
            debugbar.historyOpen = false;
            debugbar.render();
        }
    });
}
