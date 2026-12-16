/**
 * Create an element. Text is always set as text, never parsed as HTML, so SQL, log messages, and
 * cache keys from the application can't inject markup into the debugbar.
 *
 * Children may be nodes, strings, numbers, nested arrays, or `false`/`null`/`undefined`, which
 * are skipped so callers can write `condition && child`.
 */
export function h(tag, props = {}, ...children) {
    const element = document.createElement(tag);

    for (const [name, value] of Object.entries(props)) {
        if (value === undefined || value === null || value === false) {
            continue;
        }
        if (name === 'text') {
            element.textContent = String(value);
        } else if (name === 'style') {
            setStyle(element, value);
        } else if (name.startsWith('on')) {
            element.addEventListener(name.slice(2), value);
        } else if (value === true) {
            element.setAttribute(name, '');
        } else {
            element.setAttribute(name, String(value));
        }
    }

    element.append(...nodes(children));

    return element;
}

/** Turn a list of children into nodes, skipping the empty ones, for `append` and `replaceChildren`. */
export function nodes(children) {
    return children
        .flat(Infinity)
        .filter((child) => child !== undefined && child !== null && child !== false)
        .map((child) => (child instanceof Node ? child : document.createTextNode(String(child))));
}

function setStyle(element, style) {
    for (const [property, value] of Object.entries(style)) {
        if (property.startsWith('--')) {
            element.style.setProperty(property, value);
        } else {
            element.style[property] = value;
        }
    }
}
