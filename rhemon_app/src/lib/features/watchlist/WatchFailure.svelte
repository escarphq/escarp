<!-- SPDX-License-Identifier: AGPL-3.0-only -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import type { ApiFailure } from '#lib/api/client.ts';
	import Notice from '#lib/components/ui/Notice.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { describeWatchlistFailure, isWatchlistFull } from './api.ts';

	interface Props {
		failure: ApiFailure;
	}

	let { failure }: Props = $props();
</script>

<div role="alert">
	<Notice tone="danger" title={m.watchlist_change_failed()}>
		{describeWatchlistFailure(failure)}
		{#if isWatchlistFull(failure)}
			<a href={resolve('/watchlist')}>{m.watchlist_open()}</a>
		{/if}
	</Notice>
</div>
