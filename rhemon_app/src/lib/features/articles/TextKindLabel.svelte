<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import { describeTextKind, type TextKind } from './text-kind.ts';

	interface Props {
		kind: TextKind | undefined;
	}

	let { kind }: Props = $props();
</script>

{#if kind !== undefined && kind !== 'article'}
	<p class="text-kind-label" data-text-kind={kind}>
		<span class="visually-hidden">{m.text_kind_label()}</span>
		{describeTextKind(kind)}
	</p>
{/if}

<style>
	.text-kind-label {
		justify-self: start;
		padding: var(--space-1) var(--space-3);
		border: var(--border-width-thin) solid var(--color-accent);
		border-radius: var(--radius-full);
		background-color: var(--color-surface-muted);
		color: var(--color-text);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-sm);
		font-weight: var(--font-weight-semibold);
		line-height: var(--line-height-snug);
	}
</style>
