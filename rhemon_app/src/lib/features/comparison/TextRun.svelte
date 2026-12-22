<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { TextOperation } from './api.ts';
	import InterfaceText from './InterfaceText.svelte';

	interface Props {
		operation: TextOperation;
		separated?: boolean;
		children: Snippet;
	}

	let { operation, separated = false, children }: Props = $props();
</script>

{#if operation === 'insert'}<ins class={{ separated }}>
		<InterfaceText class="visually-hidden">
			[{m.comparison_text_added()}:
		</InterfaceText>{@render children()}<span class="visually-hidden">]</span>
	</ins>{:else if operation === 'delete'}<del>
		<InterfaceText class="visually-hidden">
			[{m.comparison_text_removed()}:
		</InterfaceText>{@render children()}<span class="visually-hidden">]</span>
	</del>{:else}{@render children()}{/if}

<style>
	ins,
	del {
		border-radius: var(--radius-sm);
		color: var(--color-text);
		text-decoration-thickness: var(--border-width-thin);
	}

	ins {
		background-color: color-mix(in oklab, var(--color-success) 16%, transparent);
		text-decoration-line: underline;
		text-decoration-color: var(--color-success);
		text-underline-offset: 0.2em;
	}

	.separated {
		margin-inline-start: var(--space-1);
	}

	del {
		background-color: color-mix(in oklab, var(--color-danger) 14%, transparent);
		text-decoration-line: line-through;
		text-decoration-color: var(--color-danger);
	}
</style>
