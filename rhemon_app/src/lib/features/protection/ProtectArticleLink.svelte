<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { getConsoleAccess } from '#lib/features/console/console-access.svelte.ts';
	import { m } from '#lib/paraglide/messages.js';

	interface Props {
		article: string;
	}

	let { article }: Props = $props();

	const access = getConsoleAccess();
</script>

{#if access.can('articles.protect')}
	<li>
		<a href={resolve('/console/protection/[article]', { article })}>{m.protection_start()}</a>
	</li>
{/if}

<style>
	a {
		display: inline-flex;
		align-items: center;
		min-block-size: var(--size-control);
		color: var(--color-text-muted);
		font-size: var(--font-size-sm);
		text-decoration: none;
	}

	a:hover {
		color: var(--color-text);
		text-decoration: underline;
	}
</style>
