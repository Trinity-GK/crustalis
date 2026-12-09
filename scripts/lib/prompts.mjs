// Questions in the terminal for `npm run setup`: pick one with the arrow keys, or tick several with
// space. No dependencies; only for a real terminal (check `process.stdin.isTTY` first).

import { emitKeypressEvents } from 'node:readline';

/**
 * @typedef {{ value: string, label: string, hint?: string }} Choice
 */

const dim = (text) => `\x1b[2m${text}\x1b[22m`;
const cyan = (text) => `\x1b[36m${text}\x1b[39m`;
const bold = (text) => `\x1b[1m${text}\x1b[22m`;
/** One terminal line at most: a wrapped line would throw off the redraw. */
const fit = (text) => {
    const width = (process.stdout.columns || 80) - 1;
    return text.length > width ? `${text.slice(0, width - 1)}…` : text;
};

/** One of `choices`, moved through with ↑ ↓ and taken with Enter. */
export async function select(question, choices, initial = 0) {
    let cursor = Math.max(0, initial);
    return ask(question, {
        render: () => [
            ...choices.map((choice, index) =>
                index === cursor ? `${cyan('❯')} ${bold(choice.label)}` : `  ${choice.label}`,
            ),
            '',
            dim(fit(choices[cursor].hint ?? '')),
            dim('↑ ↓ to move, Enter to choose'),
        ],
        key: (name) => {
            if (name === 'up' || name === 'k') cursor = (cursor + choices.length - 1) % choices.length;
            if (name === 'down' || name === 'j') cursor = (cursor + 1) % choices.length;
            if (name === 'return') return { done: choices[cursor].value, summary: choices[cursor].label };
        },
    });
}

/** Any of `choices`, ticked with space (`a` ticks or clears them all) and taken with Enter. */
export async function multiselect(question, choices, initial = []) {
    let cursor = 0;
    const ticked = new Set(initial);
    return ask(question, {
        render: () => [
            ...choices.map((choice, index) => {
                const box = ticked.has(choice.value) ? cyan('◼') : dim('◻');
                const label = index === cursor ? bold(choice.label) : choice.label;
                return `${index === cursor ? cyan('❯') : ' '} ${box} ${label}`;
            }),
            '',
            dim(fit(choices[cursor].hint ?? '')),
            dim(fit(`${ticked.size} chosen · ↑ ↓ to move, space to tick, a for all, Enter to confirm`)),
        ],
        key: (name) => {
            if (name === 'up' || name === 'k') cursor = (cursor + choices.length - 1) % choices.length;
            if (name === 'down' || name === 'j') cursor = (cursor + 1) % choices.length;
            if (name === 'space') {
                const value = choices[cursor].value;
                if (ticked.has(value)) ticked.delete(value);
                else ticked.add(value);
            }
            if (name === 'a') {
                const all = ticked.size === choices.length;
                ticked.clear();
                if (!all) for (const choice of choices) ticked.add(choice.value);
            }
            if (name === 'return') {
                const values = choices.map((choice) => choice.value).filter((value) => ticked.has(value));
                return { done: values, summary: values.length ? values.join(', ') : 'none' };
            }
        },
    });
}

/** Draws the question, redraws it after each key, and resolves with what `key` returns as `done`. */
function ask(question, { render, key }) {
    const { stdin, stdout } = process;
    emitKeypressEvents(stdin);
    stdin.setRawMode(true);
    stdin.resume();
    stdout.write('\x1b[?25l');

    let drawn = 0;
    const draw = (lines) => {
        if (drawn) stdout.write(`\x1b[${drawn}A\x1b[0J`);
        stdout.write(`${lines.join('\n')}\n`);
        drawn = lines.length;
    };
    draw([`${cyan('?')} ${bold(question)}`, ...render()]);

    return new Promise((resolve) => {
        const finish = () => {
            stdin.off('keypress', onKey);
            stdin.setRawMode(false);
            stdin.pause();
            stdout.write('\x1b[?25h');
        };
        const onKey = (_text, pressed = {}) => {
            if (pressed.ctrl && pressed.name === 'c') {
                finish();
                stdout.write('\n');
                process.exit(130);
            }
            const result = key(pressed.name);
            if (result) {
                draw([`${cyan('✔')} ${bold(question)} ${dim(result.summary)}`]);
                finish();
                resolve(result.done);
                return;
            }
            draw([`${cyan('?')} ${bold(question)}`, ...render()]);
        };
        stdin.on('keypress', onKey);
    });
}
