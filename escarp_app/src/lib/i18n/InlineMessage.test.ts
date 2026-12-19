// SPDX-License-Identifier: AGPL-3.0-only

import { createRawSnippet } from 'svelte';
import { render } from 'svelte/server';
import { describe, expect, it } from 'vitest';
import InlineMessage from './InlineMessage.svelte';

const children = createRawSnippet(() => ({ render: () => '<time>today</time>' }));
const second = createRawSnippet(() => ({ render: () => '<a>ada</a>' }));

function renderMessage(message: (slot: string, secondSlot: string) => string): string {
	return render(InlineMessage, { props: { message, children, second } })
		.body.split('<!--')
		.map((part) => part.split('-->').at(-1))
		.join('');
}

describe('InlineMessage', () => {
	it('places a single element without adding whitespace', () => {
		expect(renderMessage((date) => `Updated (${date}).`)).toBe('Updated (<time>today</time>).');
	});

	it('places two elements in the order of the message', () => {
		expect(renderMessage((date, author) => `${date} by ${author}.`)).toBe(
			'<time>today</time> by <a>ada</a>.'
		);
		expect(renderMessage((date, author) => `${author}, ${date}`)).toBe(
			'<a>ada</a>, <time>today</time>'
		);
	});
});
