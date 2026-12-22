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
		color: var(--color-text-muted);
		font-family: var(--font-family-sans);
		font-size: var(--font-size-meta);
		line-height: var(--line-height-snug);
	}
</style>
