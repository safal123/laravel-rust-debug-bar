// Watches the page's own fetch and XMLHttpRequest calls, so Inertia visits and AJAX requests reach
// the debugbar without a page load. Every response from the application carries X-Request-Id,
// the key its profile is stored under.

export const REQUEST_KINDS = {
    page: 'Page load',
    inertia: 'Inertia visit',
    ajax: 'AJAX',
    prefetch: 'Prefetch',
    redirect: 'Redirect',
};

/** The request that loaded the page, and the IDs of any requests that redirected to it. */
export function pageRequest(id, redirectedFrom = '') {
    return entry({
        id,
        kind: 'page',
        method: 'GET',
        path: location.pathname + location.search,
        status: null,
        redirectedFrom: idsFrom(redirectedFrom),
    });
}

/** A request that answered with a redirect, such as a form submission; its profile fills in the rest. */
export function redirectRequest(id) {
    return entry({ id, kind: 'redirect', method: null, path: null, status: null, redirectedFrom: [] });
}

/** The method and path to show for a request, with the query string the browser sent. */
export function requestLine(request) {
    const method = request.profile?.method ?? request.method ?? '';
    const path = request.path ?? request.profile?.path ?? '…';

    return `${method} ${path}`.trim();
}

/**
 * Call `onRequest` with each finished request to the application, except those to a path
 * starting with one of `ignoredPaths`. The page's requests themselves are never changed or delayed.
 */
export function watchRequests(ignoredPaths, onRequest) {
    const report = (request) => {
        try {
            const tracked = describe(request, ignoredPaths);

            if (tracked) {
                onRequest(tracked);
            }
        } catch (error) {
            console.warn('[debugbar] Could not add a request to the history.', error);
        }
    };

    watchFetch(report);
    watchXhr(report);
}

function describe({ url, method, headers, id, status, redirected, redirectedFrom }, ignoredPaths) {
    if (!id) {
        return null;
    }

    const target = new URL(url, location.href);
    if (target.origin !== location.origin || ignoredPaths.some((prefix) => target.pathname.startsWith(prefix))) {
        return null;
    }

    return entry({
        id,
        kind: kindOf(headers),
        // A redirected POST (Inertia's form submissions) ends with the GET that X-Request-Id belongs to...
        method: redirected ? 'GET' : method.toUpperCase(),
        path: target.pathname + target.search,
        status,
        redirectedFrom: idsFrom(redirectedFrom),
    });
}

function idsFrom(header) {
    return (header ?? '').split(',').filter(Boolean);
}

function kindOf(headers) {
    if (headers.get('purpose') === 'prefetch') {
        return 'prefetch';
    }

    return headers.has('x-inertia') ? 'inertia' : 'ajax';
}

function entry(request) {
    return { ...request, at: new Date(), profile: null, error: null, loading: null };
}

function watchFetch(report) {
    const nativeFetch = window.fetch;

    window.fetch = async function (input, init) {
        const response = await nativeFetch.call(this, input, init);
        const request = input instanceof Request ? input : null;

        report({
            url: response.url || new URL(request?.url ?? input, location.href).href,
            method: init?.method ?? request?.method ?? 'GET',
            headers: new Headers(init?.headers ?? request?.headers),
            id: response.headers.get('x-request-id'),
            redirectedFrom: response.headers.get('x-debugbar-redirected-from'),
            status: response.status,
            redirected: response.redirected,
        });

        return response;
    };
}

function watchXhr(report) {
    // Each is called with .call(this) below, on the request it belongs to.
    // oxlint-disable-next-line typescript/unbound-method
    const { open, setRequestHeader, send } = XMLHttpRequest.prototype;
    const requests = new WeakMap();

    XMLHttpRequest.prototype.open = function (method, url, ...rest) {
        requests.set(this, { method: String(method), url: withoutFragment(url), headers: new Headers() });

        return open.call(this, method, url, ...rest);
    };

    XMLHttpRequest.prototype.setRequestHeader = function (name, value) {
        try {
            requests.get(this)?.headers.append(name, value);
        } catch {
            // A header the Headers class rejects is still the page's to send...
        }

        return setRequestHeader.call(this, name, value);
    };

    XMLHttpRequest.prototype.send = function (body) {
        const request = requests.get(this);

        if (request) {
            this.addEventListener(
                'load',
                () => {
                    const url = this.responseURL || request.url;

                    report({
                        ...request,
                        url,
                        id: this.getResponseHeader('x-request-id'),
                        redirectedFrom: this.getResponseHeader('x-debugbar-redirected-from'),
                        status: this.status,
                        redirected: url !== request.url,
                    });
                },
                { once: true },
            );
        }

        return send.call(this, body);
    };
}

// responseURL never has a #fragment, so compare without one to tell whether the request was redirected.
function withoutFragment(url) {
    const absolute = new URL(String(url), location.href);
    absolute.hash = '';

    return absolute.href;
}
