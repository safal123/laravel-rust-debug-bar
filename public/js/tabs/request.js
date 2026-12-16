import { profileUrl } from '../api.js';
import { statusFlag } from '../components.js';
import { h } from '../dom.js';
import { formatMs, plural } from '../format.js';
import { REQUEST_KINDS } from '../history.js';

export function request(debugbar) {
    const { profile, endpoint, current } = debugbar;
    const { summary } = profile;
    const tile = (tab, value, label) =>
        h(
            'button',
            { class: 'tile', onclick: () => debugbar.update({ tab }) },
            h('span', { class: 'tile-value', text: value }),
            h('span', { class: 'tile-label', text: label }),
        );

    return h(
        'div',
        {},
        h(
            'dl',
            { class: 'details' },
            detail('Request', `${profile.method} ${profile.path}`),
            detail('Type', REQUEST_KINDS[current.kind]),
            detail('Route', profile.route ?? '—'),
            detail('Status', statusFlag(profile.status)),
            detail('Duration', formatMs(profile.duration_ms)),
            detail('Started', new Date(profile.started_at).toLocaleString()),
            detail('Request ID', h('code', { text: profile.id })),
            detail(
                'Raw data',
                h('a', { href: profileUrl(endpoint, profile.id), target: '_blank', text: 'Open as JSON' }),
            ),
        ),
        h(
            'div',
            { class: 'tiles' },
            tile(
                'queries',
                summary.query_count,
                `${plural(summary.query_count, 'query', 'queries')} in ${formatMs(summary.query_ms)}`,
            ),
            tile('queries', summary.duplicate_queries, 'duplicate queries'),
            tile('queries', summary.slow_queries, 'slow queries'),
            tile('cache', `${summary.cache_hits} / ${summary.cache_misses}`, 'cache hits / misses'),
            tile('redis', summary.redis_commands, 'Redis commands'),
            tile('http', summary.http_calls, 'HTTP calls'),
            tile('mail', summary.mails, 'mails sent'),
            tile('jobs', summary.jobs, 'jobs'),
            tile('logs', summary.logs, 'log lines'),
            tile('logs', summary.errors, 'errors'),
        ),
    );
}

function detail(term, description) {
    return [h('dt', { text: term }), h('dd', {}, description)];
}
