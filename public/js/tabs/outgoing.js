// The HTTP, Mail, and Jobs tabs: work the request sent elsewhere, the group the timeline colors aqua.

import { flag, statusFlag, table } from '../components.js';
import { h } from '../dom.js';
import { formatMs } from '../format.js';

export function http({ profile }) {
    return table(
        [
            { label: 'Method', class: 'nowrap', cell: (call) => call.method },
            { label: 'URL', cell: (call) => h('code', { class: 'sql', text: call.url }) },
            {
                label: 'Status',
                cell: (call) => [statusFlag(call.status), call.failed && flag('critical', '✕', 'Failed')],
            },
            { label: 'At', class: 'number muted', cell: (call) => formatMs(call.start_ms) },
            { label: 'Took', class: 'number', cell: (call) => formatMs(call.duration_ms) },
        ],
        profile.http,
        'No outgoing HTTP requests were made during this request.',
    );
}

export function mail({ profile }) {
    return table(
        [
            { label: 'Step', class: 'nowrap', cell: (mail) => (mail.operation === 'mail.send' ? 'Sent' : 'Rendered') },
            { label: 'Mailable', cell: (mail) => h('code', { text: mail.mailable ?? '—' }) },
            { label: 'Mailer', class: 'muted', cell: (mail) => mail.mailer ?? '—' },
            { label: 'Recipients', class: 'number', cell: (mail) => mail.recipients ?? '—' },
            {
                label: 'Took',
                class: 'number',
                cell: (mail) => [formatMs(mail.duration_ms), mail.failed && flag('critical', '✕', 'Failed')],
            },
        ],
        profile.mail,
        'No mail was rendered or sent during this request.',
    );
}

export function jobs({ profile }) {
    return table(
        [
            {
                label: 'Job',
                cell: (job) => [h('code', { text: job.name }), job.failed && flag('critical', '✕', 'Failed')],
            },
            { label: 'Connection', class: 'muted', cell: (job) => job.connection ?? '—' },
            { label: 'Queue', class: 'muted', cell: (job) => job.queue ?? '—' },
            { label: 'At', class: 'number muted', cell: (job) => formatMs(job.start_ms) },
            { label: 'Took', class: 'number', cell: (job) => formatMs(job.duration_ms) },
        ],
        profile.jobs,
        'No jobs ran during this request. Jobs sent to a queue worker run there, not here.',
    );
}
