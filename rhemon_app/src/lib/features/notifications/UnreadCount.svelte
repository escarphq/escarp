<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		count: string;
	}

	let { count }: Props = $props();
</script>

<span class="unread-count" aria-hidden="true">{count}</span>
<span class="visually-hidden">{m.notifications_unread_count({ count })}</span>

<style>
	.unread-count {
		flex: none;
		margin-inline-start: auto;
		padding-inline: var(--space-2);
		border: var(--border-width-thin) solid var(--color-control-border);
		border-radius: var(--radius-full);
		font-size: var(--font-size-xs);
		font-variant-numeric: tabular-nums;
		font-weight: var(--font-weight-semibold);
		line-height: var(--line-height-normal);
	}
</style>
