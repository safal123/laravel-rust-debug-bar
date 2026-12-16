// Taken before the debugbar starts watching the page's requests, so its own never show up in the history.
const nativeFetch = window.fetch.bind(window);

export function profileUrl(endpoint, id) {
    return `${endpoint}/${encodeURIComponent(id)}`;
}

export async function fetchProfile(endpoint, id) {
    // The profile is stored once the response finishes, which can be a moment after the page runs this script...
    for (let attempt = 0; attempt < 6; attempt++) {
        const response = await nativeFetch(profileUrl(endpoint, id), { headers: { Accept: 'application/json' } });

        if (response.ok) {
            return response.json();
        }
        if (response.status !== 404) {
            throw new Error(`The debugbar couldn't load this request (HTTP ${response.status}).`);
        }

        await new Promise((resolve) => setTimeout(resolve, 50 * 2 ** attempt));
    }

    throw new Error(
        'This request is no longer in the debugbar. Older requests are dropped after DEBUGBAR_MAX_REQUESTS.',
    );
}
